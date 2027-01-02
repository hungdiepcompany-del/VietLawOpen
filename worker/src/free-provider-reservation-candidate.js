// Atomic Free reservation primitive. No provider request, credentials store,
// schema migration or dispatch authority: caller must independently gate live mode.
// Context, storage and clock are trusted server-side seams, never caller data.
// Existing production gate and NQ110 one-shot remain unchanged.
import { verifyFreeProviderHardStopReceipt } from "./free-provider-hard-stop.js";

const MODE = "FreeProviderHardStopV1";
const COST = 160, PROJECT_CAP = 1000, KNOWN_ACCOUNT_STOP = 9000;
const HASH = /^[0-9a-f]{64}$/;
const SECRET = /^[A-Za-z0-9_-]{43,128}$/;
const MAX_TIME = 253402300799999;
const encoder = new TextEncoder();
const exact = (o, keys) => o !== null && typeof o === "object" && !Array.isArray(o) &&
  Object.keys(o).length === keys.length && keys.every(k => Object.hasOwn(o,k));
const hash = x => typeof x === "string" && HASH.test(x);
const time = x => Number.isSafeInteger(x) && x >= 0 && x <= MAX_TIME;
const day = t => new Date(t).toISOString().slice(0,10);
const admittedKeys = ["status","permission_reviewed","candidate_manifest_sha256",
  "document_version_sha256","source_sha256","prompt_sha256"];
const pinKeys = ["candidate_manifest_sha256","document_version_sha256","source_sha256","prompt_sha256"];
const deny = reason => Object.freeze({
  status:"DeferredCandidateOnly", reason, reservation_committed:false, dispatch_authorized:false,
});
const rowInt = (x,min,max) => Number.isSafeInteger(x) && x >= min && x <= max;
const rows = (sql,q,...args) => sql.exec(q,...args).toArray();

async function internalAuthorized(header, internal, admin) {
  if (typeof internal !== "string" || !SECRET.test(internal) ||
      typeof admin !== "string" || !SECRET.test(admin) || internal === admin ||
      typeof header !== "string" || !header.startsWith("Bearer ") ||
      !SECRET.test(header.slice(7))) return false;
  const a = new Uint8Array(await crypto.subtle.digest("SHA-256",encoder.encode(internal)));
  const b = new Uint8Array(await crypto.subtle.digest("SHA-256",encoder.encode(header.slice(7))));
  let diff = 0;
  for (let i=0;i<32;i++) diff |= a[i]^b[i];
  return diff === 0;
}
function active(receipt,now) {
  return time(now) && receipt.plan_observed_at_ms <= now && now < receipt.expires_at_ms &&
    day(now) === day(receipt.plan_observed_at_ms);
}

// The separate reviewed-mode flag and independently validated immutable source
// admission are not obtainable from the request. The future controller must
// provide these only after the existing source/approval/custody gates; do not
// pass an HTTP-supplied object here. The signed ADMIN receipt attestation does
// NOT verify a native numeric meter or grant spend/dispatch permission.
export async function reserveFreeProviderCandidate(request, trusted, storage, clock = Date.now) {
  try {
    if (!exact(trusted,["reviewed_mode","admission","receipt_trust","internal_secret","admin_secret"]) ||
        trusted.reviewed_mode !== MODE) return deny("MODE_OFF");
    if (!exact(request,["authorization","source_sha256","prompt_sha256","dispatch_id",
      "receipt_raw","receipt_signature"]) ||
      ![request.source_sha256,request.prompt_sha256,request.dispatch_id].every(hash) ||
      request.dispatch_id !== request.prompt_sha256) return deny("INVALID_REQUEST");
    const req = {...request};
    const a = trusted.admission;
    if (!exact(a,admittedKeys) || a.status !== "AdmittedImmutableSection" ||
        a.permission_reviewed !== true || !pinKeys.every(k=>hash(a[k]))) return deny("NOT_ADMITTED");
    const admitted = {...a};
    const t = trusted.receipt_trust;
    if (!t || typeof t !== "object" || !pinKeys.every(k=>t[k]===admitted[k]) ||
        req.source_sha256!==admitted.source_sha256 || req.prompt_sha256!==admitted.prompt_sha256)
      return deny("ADMISSION_MISMATCH");
    // Snapshot trusted verification pins and separate independent secrets
    // before async authentication; the receipt verifier enforces exact fields.
    const trust = {...t, admin_public_jwk: {...t.admin_public_jwk}};
    if (!await internalAuthorized(req.authorization,trusted.internal_secret,trusted.admin_secret))
      return deny("INTERNAL_AUTH");
    const before = clock();
    if (!time(before)) return deny("CLOCK_INVALID");
    const receipt = await verifyFreeProviderHardStopReceipt(req.receipt_raw,req.receipt_signature,trust,before);
    const verifiedAt=clock();
    if (!receipt || !active(receipt,verifiedAt) || verifiedAt<before) return deny("PLAN_RECEIPT_INVALID");
    if (!storage || typeof storage.transactionSync !== "function" || typeof storage.sql?.exec !== "function")
      return deny("STORAGE_UNAVAILABLE");
    const sql = storage.sql;
    return storage.transactionSync(()=>{
      const now=clock();
      if (!active(receipt,now) || now<verifiedAt) return deny("PLAN_RECEIPT_EXPIRED");
      const utc=day(now), midnight=Date.parse(utc+"T00:00:00Z");
      if (midnight+86400000-now<=120000) return deny("UTC_ROLLOVER");
      const locks=rows(sql,"SELECT auth_block FROM project_lock WHERE id=1");
      if (locks.length!==1 || locks[0].auth_block!==0) return deny("AUTH_BLOCK");
      // Lifetime dedup across both legacy and candidate use; never change or
      // clear the existing one_shot_claim table.
      if (rows(sql,"SELECT id FROM reservation WHERE id=? OR (source_sha256=? AND prompt_sha256=?) LIMIT 1",
        req.dispatch_id,req.source_sha256,req.prompt_sha256).length) return deny("DUPLICATE");
      const budgets=rows(sql,"SELECT * FROM day_budget WHERE day=?",utc);
      if (budgets.length>1) return deny("STORAGE_INVALID");
      const budget=budgets[0]??{reserved:0,proof_ms:-1,consumed_highwater:0,blocked:0};
      // A missing row's defaults are ONLY local bookkeeping. Any retained
      // consumption highwater remains a conservative lower bound, not fresh
      // account usage or proof that 1,000 neurons of shared headroom remain.
      if (!rowInt(budget.reserved,0,PROJECT_CAP) || !rowInt(budget.proof_ms,-1,now) ||
          !rowInt(budget.consumed_highwater,0,10000) || !rowInt(budget.blocked,0,1))
        return deny("STORAGE_INVALID");
      if (budget.blocked) return deny("DAY_BLOCK");
      const pending=rows(sql,"SELECT COUNT(*) AS n FROM reservation WHERE day < ? AND (finished_ms IS NULL OR finished_ms >= ?)",utc,midnight);
      if (pending.length!==1 || !rowInt(pending[0].n,0,Number.MAX_SAFE_INTEGER/COST))
        return deny("STORAGE_INVALID");
      const carry=pending[0].n*COST;
      if (budget.reserved+carry+COST>PROJECT_CAP ||
          budget.consumed_highwater+budget.reserved+carry+COST>KNOWN_ACCOUNT_STOP)
        return deny("LOCAL_CAP");
      if (budgets.length===0) sql.exec("INSERT INTO day_budget(day) VALUES (?)",utc);
      sql.exec("UPDATE day_budget SET reserved=reserved+? WHERE day=?",COST,utc);
      sql.exec("INSERT INTO reservation(id,day,source_sha256,prompt_sha256,reserved_ms) VALUES(?,?,?,?,?)",
        req.dispatch_id,utc,req.source_sha256,req.prompt_sha256,now);
      const saved=rows(sql,"SELECT id,day,source_sha256,prompt_sha256 FROM reservation WHERE id=?",req.dispatch_id);
      const committed=rows(sql,"SELECT reserved FROM day_budget WHERE day=?",utc);
      if(saved.length!==1 || saved[0].id!==req.dispatch_id || saved[0].day!==utc ||
         saved[0].source_sha256!==req.source_sha256 || saved[0].prompt_sha256!==req.prompt_sha256 ||
         committed.length!==1 || committed[0].reserved!==budget.reserved+COST ||
         !active(receipt,clock()))
        throw new Error("reservation readback");
      return Object.freeze({status:"ReservationCommittedCandidateOnly",reservation_id:req.dispatch_id,
        plan_receipt_sha256:receipt.receipt_sha256,reserved_neurons:COST,
        meter_state:"unavailable",shared_headroom_verified:false,
        reservation_committed:true,dispatch_authorized:false});
    });
  } catch { return deny("STORAGE_OR_VERIFICATION_UNAVAILABLE"); }
}
