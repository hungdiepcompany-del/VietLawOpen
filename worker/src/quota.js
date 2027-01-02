import { receiptModeConfigured,loadReceiptBinding,verifyReceiptBinding,receiptActive,exactReceiptQuery,lookupHistoricalReceipt,unknownReceipt } from "./receipt-read.js";
import { signedModeConfigured, loadOneShot, verifyOneShot, activeAt } from "./one-shot.js";
import {normalTrialConfigured,normalTrialModeValid,parseNormalTrialRequest,loadNormalTrial,signedNormalTrial} from "./normal-free-trial.js";
import {reserveFreeProviderCandidate} from "./free-provider-reservation-candidate.js";
import {TRIAL_SOURCE,TRIAL_PROMPT,TRIAL_VERSION,TRIAL_MANIFEST} from "./normal-trial-admitted.js";
// VietLawOpen Workers AI quota. One named SQLite-backed DO for the whole project.
// Account-level attestation is necessarily shared-usage evidence, not an atomic
// reservation for other Workers; provider-enforced Free plan remains mandatory.
const MODEL = "@cf/aisingapore/gemma-sea-lion-v4-27b-it";
const PROJECT_CAP = 1000;
const ACCOUNT_STOP = 9000; // leave >=1000 shared Free neurons as safety headroom
const COST = 160; // fixed conservative upper bound for separately enforced request limits
const PROOF_MAX_AGE_MS = 5 * 60 * 1000;
const HASH = /^[0-9a-f]{64}$/;
const OUTCOMES = new Set(["success", "authorization", "rate", "quota", "uncertain"]);
const dayOf = ms => new Date(ms).toISOString().slice(0, 10);
const response = (status, body) => Response.json(body, { status, headers: {"cache-control": "no-store"} });
const deny = (status, reason) => response(status, { error: reason });

function exact(o, keys) {
  return o !== null && typeof o === "object" && !Array.isArray(o)
    && Object.keys(o).length === keys.length && keys.every(k => Object.hasOwn(o, k));
}
function parseUtc(s) {
  if (typeof s !== "string" || !/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d{3})?Z$/.test(s)) return NaN;
  const ms = Date.parse(s);
  if (!Number.isFinite(ms)) return NaN;
  const iso = s.includes(".") ? s : s.replace("Z", ".000Z");
  return new Date(ms).toISOString() === iso ? ms : NaN;
}
function validatedProof(o, now) {
  if (!exact(o, ["day", "checked_at", "plan", "model", "consumed_neurons",
    "account_plan_verified_free", "model_available"])) return null;
  const stamp = parseUtc(o.checked_at);
  if (!Number.isFinite(stamp) || stamp > now || now - stamp > PROOF_MAX_AGE_MS
    || o.day !== dayOf(now) || dayOf(stamp) !== o.day
    || o.plan !== "free" || o.model !== MODEL
    || o.account_plan_verified_free !== true || o.model_available !== true
    || !Number.isSafeInteger(o.consumed_neurons) || o.consumed_neurons < 0
    || o.consumed_neurons > 10000) return null;
  return { day: o.day, stamp, consumed: o.consumed_neurons };
}
async function jsonBody(request,raw=false,limit=4096) {
  const length = request.headers.get("content-length");
  if (length !== null && (!/^\d+$/.test(length) || Number(length) > limit)) throw new Error("body");
  const reader = request.body?.getReader();
  if (!reader) throw new Error("body");
  let size = 0;
  const chunks = [];
  try {
    for (;;) {
      const {done,value} = await reader.read();
      if (done) break;
      size += value.byteLength;
      if (size > limit) { await reader.cancel(); throw new Error("body"); }
      chunks.push(value);
    }
  } finally { reader.releaseLock(); }
  const data = new Uint8Array(size);
  let offset = 0;
  for (const chunk of chunks) { data.set(chunk,offset); offset += chunk.byteLength; }
  const decoded=new TextDecoder("utf-8",{fatal:true}).decode(data);
  return raw?decoded:JSON.parse(decoded);
}
function proofTokenMatches(request, secret) {
  if (typeof secret !== "string" || secret.length < 32 || secret.length > 256) return false;
  const supplied = request.headers.get("authorization");
  const expected = "Bearer " + secret;
  if (supplied === null || supplied.length !== expected.length) return false;
  let diff = 0;
  for (let i = 0; i < expected.length; ++i) diff |= supplied.charCodeAt(i) ^ expected.charCodeAt(i);
  return diff === 0;
}

export class Quota {
  constructor(ctx, env) {
    this.ctx = ctx;
    this.env = env;
    this.sql = ctx.storage.sql;
    // Missing/invalid receipt config must never initialize or migrate storage.
    if(receiptModeConfigured(env))return;
    ctx.blockConcurrencyWhile(async () => {
      ctx.storage.transactionSync(() => {
        this.sql.exec("CREATE TABLE IF NOT EXISTS project_lock(id INTEGER PRIMARY KEY CHECK(id=1), auth_block INTEGER NOT NULL CHECK(auth_block IN (0,1)))");
        this.sql.exec("INSERT OR IGNORE INTO project_lock(id,auth_block) VALUES(1,0)");
        this.sql.exec(`CREATE TABLE IF NOT EXISTS day_budget (
          day TEXT PRIMARY KEY, reserved INTEGER NOT NULL DEFAULT 0,
          proof_ms INTEGER NOT NULL DEFAULT -1, consumed_highwater INTEGER NOT NULL DEFAULT 0,
          blocked INTEGER NOT NULL DEFAULT 0,
          CHECK(reserved BETWEEN 0 AND 1000),
          CHECK(consumed_highwater BETWEEN 0 AND 10000),
          CHECK(blocked IN (0,1))
        )`);
        this.sql.exec(`CREATE TABLE IF NOT EXISTS reservation (
          id TEXT PRIMARY KEY, day TEXT NOT NULL, source_sha256 TEXT NOT NULL,
          prompt_sha256 TEXT NOT NULL, reserved_ms INTEGER NOT NULL, finished_ms INTEGER,
          outcome TEXT CHECK(outcome IS NULL OR outcome IN ('success','authorization','rate','quota','uncertain')),
          UNIQUE(source_sha256,prompt_sha256)
        )`);
        this.sql.exec("CREATE TABLE IF NOT EXISTS one_shot_claim (id TEXT PRIMARY KEY, binding_sha256 TEXT NOT NULL, claimed_ms INTEGER NOT NULL)");
      });
    });
  }
  ensureDay(day) {
    this.sql.exec("INSERT OR IGNORE INTO day_budget(day) VALUES (?)", day);
  }
  dayRow(day) {
    return this.sql.exec("SELECT * FROM day_budget WHERE day=?", day).toArray()[0];
  }
  setProof(p) {
    this.ensureDay(p.day);
    // A delayed or lower usage reading must never reduce the day's highwater.
    this.sql.exec("UPDATE day_budget SET proof_ms=MAX(proof_ms,?), consumed_highwater=MAX(consumed_highwater,?) WHERE day=?",
      p.stamp,p.consumed,p.day);
  }
  envProof(now) {
    // A trusted operator updates a Worker secret or calls the private proof endpoint.
    // Never trust usage evidence from a public request.
    const raw=this.env.ACCOUNT_FREE_PROOF_JSON;
    if (typeof raw !== "string" || raw.length>4096) return null;
    try { return validatedProof(JSON.parse(raw),now); } catch { return null; }
  }
  reserve(o, now, oneShot = null) {
    if (!exact(o,oneShot?["source_sha256","prompt_sha256","dispatch_id","one_shot_id","binding_sha256"]:["source_sha256","prompt_sha256","dispatch_id"])
      || ![o.source_sha256,o.prompt_sha256,o.dispatch_id].every(s=>typeof s==="string" && HASH.test(s))) {
      return deny(400,"invalid reservation");
    }
    if(oneShot && (o.source_sha256!==oneShot.source_sha256||o.prompt_sha256!==oneShot.prompt_sha256||
      o.dispatch_id!==oneShot.prompt_sha256||o.one_shot_id!==oneShot.one_shot_id||
      o.binding_sha256!==oneShot.binding_sha256||!activeAt(oneShot,now)))return deny(403,"invalid candidate");
    const day=dayOf(now);
    return this.ctx.storage.transactionSync(() => {
      // A valid signed one-shot id is consumed once even on a denied reservation.
      if(oneShot){
        if(this.sql.exec("SELECT id FROM one_shot_claim LIMIT 1").toArray().length)return deny(409,"candidate consumed");
        this.sql.exec("INSERT INTO one_shot_claim(id,binding_sha256,claimed_ms) VALUES(?,?,?)",o.one_shot_id,o.binding_sha256,now);
      }
      // Fail-closed if no fresh proof or valid operator attestation.
      if(this.sql.exec("SELECT auth_block FROM project_lock WHERE id=1").toArray()[0]?.auth_block!==0) return deny(429,"authorization blocked; operator review required");
      const p=this.envProof(now);
      if (p) this.setProof(p);
      else if (this.env.ACCOUNT_FREE_PROOF_JSON !== undefined) return deny(503,"configured proof invalid or stale");
      const duplicate=this.sql.exec("SELECT id FROM reservation WHERE id=? OR (source_sha256=? AND prompt_sha256=?) LIMIT 1",
        o.dispatch_id,o.source_sha256,o.prompt_sha256).toArray();
      if (duplicate.length) return deny(409,"already reserved; never dispatch again");
      // One exact independently attested native Free candidate may rely on
      // provider hard stop when numerical account-wide usage is unavailable.
      // No fabricated counter or proof timestamp: preserve the known lower
      // bound, and never relax the ordinary numerical-proof route.
      if(oneShot)this.ensureDay(day);
      const budget=this.dayRow(day);
      if (!budget || (!oneShot&&(budget.proof_ms < 0 || now-budget.proof_ms>PROOF_MAX_AGE_MS || budget.proof_ms>now)) || (oneShot&&budget.proof_ms>now)) {
        return deny(503,"fresh verified Free usage proof unavailable");
      }
      if (budget.blocked) return deny(429,"day blocked by previous provider outcome");
      // Carry unresolved prior-day reservations conservatively. Never refund or
      // let a restart/UTC rollover unlock an in-flight dispatch.
      const carry=this.sql.exec("SELECT COUNT(*) AS n FROM reservation WHERE day < ? AND (finished_ms IS NULL OR finished_ms >= ?)",
        day,Date.parse(day+"T00:00:00Z")).toArray()[0].n * COST;
      if (budget.reserved + carry + COST > PROJECT_CAP
        || budget.consumed_highwater + budget.reserved + carry + COST > ACCOUNT_STOP) {
        return deny(429,"project or shared guardrail reached");
      }
      // Avoid midnight boundary by not starting in final 2 minutes UTC; caller
      // also uses a bounded deadline. Finish metadata must still be recorded.
      if (Date.parse(day+"T00:00:00Z")+86400000-now <= 120000) {
        return deny(429,"UTC rollover guard");
      }
      this.sql.exec("UPDATE day_budget SET reserved=reserved+? WHERE day=?",COST,day);
      this.sql.exec("INSERT INTO reservation(id,day,source_sha256,prompt_sha256,reserved_ms) VALUES(?,?,?,?,?)",
        o.dispatch_id,day,o.source_sha256,o.prompt_sha256,now);
      return response(200,{reservation_id:o.dispatch_id});
    });
  }
  finish(o, now) {
    if (!exact(o,["reservation_id","outcome"]) || typeof o.reservation_id!=="string"
      || !HASH.test(o.reservation_id) || !OUTCOMES.has(o.outcome)) return deny(400,"invalid outcome");
    return this.ctx.storage.transactionSync(() => {
      const r=this.sql.exec("SELECT day,outcome FROM reservation WHERE id=?",o.reservation_id).toArray()[0];
      if (!r) return deny(404,"unknown reservation");
      if (r.outcome!==null) return r.outcome===o.outcome?response(200,{finished:true}):deny(409,"outcome already recorded");
      this.sql.exec("UPDATE reservation SET outcome=?,finished_ms=? WHERE id=?",o.outcome,now,o.reservation_id);
      // No refund, even if no response was received. Hard-stop on any provider failure
      // until the next UTC day (which must have a new proof); no automatic retry.
      if (o.outcome==="authorization") this.sql.exec("UPDATE project_lock SET auth_block=1 WHERE id=1");
      if (o.outcome!=="success") {
        this.sql.exec("UPDATE day_budget SET blocked=1 WHERE day=?",r.day);
        const today=dayOf(now);
        if (today!==r.day) {
          this.ensureDay(today);
          this.sql.exec("UPDATE day_budget SET blocked=1 WHERE day=?",today);
        }
      }
      return response(200,{finished:true});
    });
  }
  async fetchNormalTrial(request,url) {
    if(!normalTrialModeValid(this.env)||url.origin!=="https://quota.internal"||url.search||
       request.method!=="POST"||!["/reserve-normal-free-trial","/finish"].includes(url.pathname))
      return deny(403,"normal trial not authorized");
    if(!proofTokenMatches(request,this.env.INTERNAL_BEARER_SECRET))return deny(403,"not authorized");
    try{
      if(url.pathname==="/finish"){
        const o=await jsonBody(request);
        if(!exact(o,["reservation_id","outcome"])||o.reservation_id!==TRIAL_PROMPT)return deny(403,"wrong candidate");
        return this.finish(o,Date.now());
      }
      const signed=signedNormalTrial(this.env);
      const req=parseNormalTrialRequest(await jsonBody(request,true,signed?6144:4096),signed);
      if(!req)return deny(400,"invalid normal trial");
      const scope=await loadNormalTrial(this.env,req,Date.now());
      if(!scope)return deny(403,"invalid plan or candidate");
      const item=scope.admitted[TRIAL_SOURCE];
      if(!item||item.permission_reviewed!==true||item.scope!=="section-only"||
         item.document_version_sha256!==TRIAL_VERSION||item.prompt_sha256!==TRIAL_PROMPT)
        return deny(403,"source not admitted");
      const trusted={reviewed_mode:"FreeProviderHardStopV1",
        admission:{status:"AdmittedImmutableSection",permission_reviewed:true,
          candidate_manifest_sha256:TRIAL_MANIFEST,document_version_sha256:TRIAL_VERSION,
          source_sha256:TRIAL_SOURCE,prompt_sha256:TRIAL_PROMPT},
        receipt_trust:scope.trust,internal_secret:this.env.INTERNAL_BEARER_SECRET,admin_secret:this.env.ADMIN_BEARER_SECRET};
      const receipt=await reserveFreeProviderCandidate({authorization:request.headers.get("authorization"),
        source_sha256:TRIAL_SOURCE,prompt_sha256:TRIAL_PROMPT,dispatch_id:TRIAL_PROMPT,
        receipt_raw:req.receipt_raw,receipt_signature:req.receipt_signature},trusted,this.ctx.storage);
      // This private response certifies the reservation only; it is never a
      // public dispatch permit or a native usage meter.
      return receipt.reservation_committed===true?response(200,receipt):deny(503,"normal reservation deferred");
    }catch{return deny(503,"normal trial storage unavailable");}
  }
  async fetch(request) {
    const url=new URL(request.url);
    if(normalTrialConfigured(this.env))return await this.fetchNormalTrial(request,url);
    if(receiptModeConfigured(this.env)){
      if(url.origin!=="https://quota.internal"||url.search||request.method!=="POST"||url.pathname!=="/receipt")return deny(404,"not found");
      if(request.headers.has("authorization"))return deny(403,"not authorized");
      try{
        const b=await loadReceiptBinding(this.env,Date.now());
        if(!await verifyReceiptBinding(b,request.headers.get("x-vietlaw-receipt-signature"),Date.now()))return deny(403,"not authorized");
        const raw=await jsonBody(request,true);
        if(!exactReceiptQuery(raw))return deny(400,"invalid request");
        if(!receiptActive(b,Date.now()))return response(200,unknownReceipt());
        const result=lookupHistoricalReceipt(this.sql,Date.now());
        return response(200,receiptActive(b,Date.now())?result:unknownReceipt());
      }catch{return response(200,unknownReceipt("DO_RESPONSE_INVALID"));}
    }
    if (url.origin!=="https://quota.internal" || url.search || request.method!=="POST") return deny(404,"not found");
    if (!["/reserve","/reserve-one-shot","/finish","/proof"].includes(url.pathname)) return deny(404,"not found");
    if (url.pathname==="/proof" && (this.env.ADMIN_BEARER_SECRET === this.env.INTERNAL_BEARER_SECRET || !proofTokenMatches(request,this.env.ADMIN_BEARER_SECRET))) return deny(403,"proof update not authorized");
    let o;
    try {o=await jsonBody(request);} catch {return deny(400,"invalid body");}
    const now=Date.now();
    try {
      if (url.pathname==="/reserve") {
        if(signedModeConfigured(this.env))return deny(403,"candidate mode isolates ordinary reserve");
        return this.reserve(o,now);
      }
      if(url.pathname==="/reserve-one-shot"){
        const b=await loadOneShot(this.env,now);
        if(!await verifyOneShot(b,request.headers.get("x-vietlaw-one-shot-signature"),Date.now()))return deny(403,"candidate not authorized");
        return this.reserve(o,Date.now(),b);
      }
      if (url.pathname==="/finish") return this.finish(o,now);
      const p=validatedProof(o,now);
      if (!p) {
        // An authenticated operator reporting an unusable plan/model or stale evidence
        // revokes current-day admission until a new valid proof is provided.
        this.ctx.storage.transactionSync(()=>{
          const day=dayOf(now); this.ensureDay(day);
          this.sql.exec("UPDATE day_budget SET proof_ms=-1 WHERE day=?",day);
        });
        return deny(400,"invalid or stale proof");
      }
      this.ctx.storage.transactionSync(()=>this.setProof(p));
      return response(200,{accepted:true});
    } catch {
      // No network dispatch permitted if SQLite/DO transaction is unavailable.
      return deny(503,"quota storage unavailable");
    }
  }
}
