// Disabled by default, exact historical one-shot ledger lookup only.
// No inference, bearer fallback, provider credentials, keys or record writes.
const HASH=/^[0-9a-f]{64}$/;
const B64=/^[A-Za-z0-9_-]+$/;
export const TARGET=Object.freeze({
  one_shot_id:"ce1b86aae9a279a6f9757fb96fc5951f0888ac146f6fdbebf5cc7517f3795dd3",
  prior_binding_sha256:"24751891d7332e3d2af38cc111c8f8477d3f0dc3d4c179a073f1c46f59b32b16",
  source_sha256:"9be2e0fc53e46cc81c08e50a44674e48cc4c889eb71aefa9182fbcb0ef55af15",
  prompt_sha256:"0d2b7c62f6014b0313878af37d2e8fc6ce5bc311f24d94240012b2d8e0383c3c",
  document_version_sha256:"098cda19b333ddf6f0ef0a3de52232f1f8dcc5d54ea559eaf76e573c5ebad884",
  account_sha256:"7caae03142e7e3263725909a4556235d484d3ef4006486aa462274dfd82b79d9",
  quota_namespace_sha256:"11259857f451406490e5561fd50e1662ea170dcfce5a73cc2cd407ea0853cbed",
});
const START=Date.parse("2026-12-31T07:05:31.155Z"), END=Date.parse("2026-12-31T07:08:57.183Z");
const OUTCOMES=new Set(["success","authorization","rate","quota","uncertain"]);
const encoder=new TextEncoder();
const hash=s=>typeof s==="string"&&HASH.test(s);
const exact=(o,keys)=>o!==null&&typeof o==="object"&&!Array.isArray(o)&&Object.keys(o).length===keys.length&&keys.every(k=>Object.hasOwn(o,k));
async function sha(s){return Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256",encoder.encode(s))),b=>b.toString(16).padStart(2,"0")).join("");}
function decode(s,n){
  if(typeof s!=="string"||!B64.test(s)||s.length!==Math.ceil(n*8/6))return null;
  try{
    const raw=atob(s.replaceAll("-","+").replaceAll("_","/")+"=".repeat((4-s.length%4)%4));
    if(raw.length!==n||btoa(raw).replaceAll("+","-").replaceAll("/","_").replace(/=+$/,"")!==s)return null;
    return Uint8Array.from(raw,c=>c.charCodeAt(0));
  }catch{return null;}
}
export function receiptModeConfigured(env){return env.RECEIPT_MODE!==undefined;}
export function receiptActive(b,now){return !!b&&Number.isSafeInteger(now)&&now>=b.issued_at_ms&&now<b.expires_at_ms;}
export async function loadReceiptBinding(env,now){
  if(env.RECEIPT_MODE!=="signed-read-v1"||env.ONE_SHOT_MODE!==undefined||env.ENABLE_INFERENCE!=="false"||env.ACCOUNT_PLAN_VERIFIED!=="UNVERIFIED")return null;
  const raw=env.RECEIPT_BINDING_JSON,pin=env.RECEIPT_BINDING_SHA256;
  if(typeof raw!=="string"||raw.length>4096||!hash(pin)||await sha(raw)!==pin)return null;
  let b;try{b=JSON.parse(raw);}catch{return null;}
  if(!exact(b,["schema",...Object.keys(TARGET),"candidate_manifest_sha256","lookup_id","issued_at_ms","expires_at_ms","public_jwk"])||
    JSON.stringify(b)!==raw||b.schema!==1||!Object.keys(TARGET).every(k=>b[k]===TARGET[k])||
    !hash(b.candidate_manifest_sha256)||b.candidate_manifest_sha256!==env.RECEIPT_CANDIDATE_MANIFEST_SHA256||!hash(b.lookup_id)||
    !Number.isSafeInteger(b.issued_at_ms)||!Number.isSafeInteger(b.expires_at_ms)||b.issued_at_ms<END||
    b.expires_at_ms-b.issued_at_ms<1||b.expires_at_ms-b.issued_at_ms>300000||!receiptActive(b,now)||
    !exact(b.public_jwk,["kty","crv","x","y"])||b.public_jwk.kty!=="EC"||b.public_jwk.crv!=="P-256"||
    !decode(b.public_jwk.x,32)||!decode(b.public_jwk.y,32))return null;
  return Object.freeze({...b,binding_sha256:pin});
}
export function receiptSignedMessage(b){
  return JSON.stringify(["VietLawOpen/receipt/v1","POST","/receipt",b.binding_sha256,b.candidate_manifest_sha256,b.lookup_id,b.one_shot_id,b.prior_binding_sha256,b.source_sha256,b.prompt_sha256,b.document_version_sha256,b.account_sha256,b.quota_namespace_sha256,b.issued_at_ms,b.expires_at_ms]);
}
export async function verifyReceiptBinding(b,signature,now){
  if(!receiptActive(b,now))return false;
  const bytes=decode(signature,64);if(!bytes)return false;
  try{
    const key=await crypto.subtle.importKey("jwk",b.public_jwk,{name:"ECDSA",namedCurve:"P-256"},false,["verify"]);
    return await crypto.subtle.verify({name:"ECDSA",hash:"SHA-256"},key,bytes,encoder.encode(receiptSignedMessage(b)));
  }catch{return false;}
}
export const QUERY=JSON.stringify({one_shot_id:TARGET.one_shot_id,prior_binding_sha256:TARGET.prior_binding_sha256});
export function exactReceiptQuery(raw){return raw===QUERY;}
const UNKNOWN_REASONS=new Set([
  "SINGLETON_ABSENT_RESERVATION_SCHEMA_MATCHED","EXPECTED_SCHEMA_ABSENT","EXPECTED_SCHEMA_MISMATCH",
  "QUERY_ERROR","ROW_INCONSISTENT","PREEXISTING_RESERVATION","DO_AUTH_OR_BINDING_INVALID",
  "DO_RESPONSE_INVALID","EXPIRED_OR_UNAVAILABLE",
]);
function status(status,reservation_exists=null,reserved_project_neurons=null,outcome=null,reason=null){
  return {status,reservation_exists,reserved_project_neurons,outcome,reason};
}
export const unknownReceipt=(reason="EXPIRED_OR_UNAVAILABLE")=>status("Unknown",null,null,null,UNKNOWN_REASONS.has(reason)?reason:"DO_RESPONSE_INVALID");
export function validReceiptStatus(o){
  if(!exact(o,["status","reservation_exists","reserved_project_neurons","outcome","reason"]))return false;
  if(o.status==="Unknown")return o.reservation_exists===null&&o.reserved_project_neurons===null&&o.outcome===null&&UNKNOWN_REASONS.has(o.reason);
  if(o.reason!==null)return false;
  if(["NoClaim","ClaimedNoReservation"].includes(o.status))return o.reservation_exists===false&&o.reserved_project_neurons===null&&o.outcome===null;
  if(o.reservation_exists!==true||o.reserved_project_neurons!==160)return false;
  return (o.status==="ReservedPending"&&o.outcome===null)||(o.status==="Finished"&&OUTCOMES.has(o.outcome));
}
// Only SELECTs, no schema creation/repair/transaction write. A missing table,
// different shape or inconsistent historical row is Unknown, not proof of zero.
const CLAIM_SCHEMA="CREATE TABLE one_shot_claim (id TEXT PRIMARY KEY, binding_sha256 TEXT NOT NULL, claimed_ms INTEGER NOT NULL)";
const RESERVATION_SCHEMA="CREATE TABLE reservation (id TEXT PRIMARY KEY, day TEXT NOT NULL, source_sha256 TEXT NOT NULL, prompt_sha256 TEXT NOT NULL, reserved_ms INTEGER NOT NULL, finished_ms INTEGER, outcome TEXT CHECK(outcome IS NULL OR outcome IN ('success','authorization','rate','quota','uncertain')), UNIQUE(source_sha256,prompt_sha256))";
const normalize=s=>typeof s==="string"?s.replace(/\s+/g," ").trim().replace(/^CREATE TABLE IF NOT EXISTS /i,"CREATE TABLE ").replace(/\( /g,"(").replace(/ ,/g,",").replace(/ \)/g,")"):"";
function exactHistoricalReservation(r,now) {
  return r.id===TARGET.prompt_sha256&&r.source_sha256===TARGET.source_sha256&&r.prompt_sha256===TARGET.prompt_sha256&&
    Number.isSafeInteger(r.reserved_ms)&&r.reserved_ms>=0&&r.reserved_ms<=now&&r.day===new Date(r.reserved_ms).toISOString().slice(0,10)&&
    ((r.finished_ms===null&&r.outcome===null)||(Number.isSafeInteger(r.finished_ms)&&r.finished_ms>=r.reserved_ms&&r.finished_ms<=now&&OUTCOMES.has(r.outcome)));
}
export function lookupHistoricalReceipt(sql,now){
  try{
    if(!Number.isSafeInteger(now)||now<END)return unknownReceipt("EXPIRED_OR_UNAVAILABLE");
    const schema=sql.exec("SELECT name,type,sql FROM sqlite_master WHERE name IN ('one_shot_claim','reservation') ORDER BY name").toArray();
    const singleton=schema.find(x=>x.name==="one_shot_claim"),reservation=schema.find(x=>x.name==="reservation");
    if(schema.length!==Number(!!singleton)+Number(!!reservation)||
       (singleton&&(singleton.type!=="table"||normalize(singleton.sql)!==normalize(CLAIM_SCHEMA)))||
       (reservation&&(reservation.type!=="table"||normalize(reservation.sql)!==normalize(RESERVATION_SCHEMA))))return unknownReceipt("EXPECTED_SCHEMA_MISMATCH");
    if(!reservation)return unknownReceipt("EXPECTED_SCHEMA_ABSENT");
    const reservations=sql.exec("SELECT id,day,source_sha256,prompt_sha256,reserved_ms,finished_ms,outcome FROM reservation WHERE id=? OR (source_sha256=? AND prompt_sha256=?) LIMIT 2",TARGET.prompt_sha256,TARGET.source_sha256,TARGET.prompt_sha256).toArray();
    if(reservations.length>1||(reservations.length===1&&!exactHistoricalReservation(reservations[0],now)))return unknownReceipt("ROW_INCONSISTENT");
    if(!singleton)return unknownReceipt(reservations.length?"PREEXISTING_RESERVATION":"SINGLETON_ABSENT_RESERVATION_SCHEMA_MATCHED");
    const claims=sql.exec("SELECT binding_sha256,claimed_ms FROM one_shot_claim WHERE id=? LIMIT 2",TARGET.one_shot_id).toArray();
    if(claims.length>1)return unknownReceipt("ROW_INCONSISTENT");
    if(!claims.length)return reservations.length?unknownReceipt("PREEXISTING_RESERVATION"):status("NoClaim",false);
    const c=claims[0];
    if(c.binding_sha256!==TARGET.prior_binding_sha256||!Number.isSafeInteger(c.claimed_ms)||c.claimed_ms<START||c.claimed_ms>=END)return unknownReceipt("ROW_INCONSISTENT");
    if(!reservations.length)return status("ClaimedNoReservation",false);
    const r=reservations[0];
    if(r.reserved_ms!==c.claimed_ms||r.day!=="2026-12-31")return unknownReceipt("ROW_INCONSISTENT");
    if(r.finished_ms===null)return status("ReservedPending",true,160);
    return status("Finished",true,160,r.outcome);
  }catch{return unknownReceipt("QUERY_ERROR");}
}
