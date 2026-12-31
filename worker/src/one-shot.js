// Candidate-only signed one-shot. No key generation, credential storage,
// network or runtime deployment. Controller pins exact immutable candidate
// and actual CT Free hard-stop proof before any explicit enablement.
const HASH=/^[0-9a-f]{64}$/;
const B64=/^[A-Za-z0-9_-]+$/;
const SOURCE="9be2e0fc53e46cc81c08e50a44674e48cc4c889eb71aefa9182fbcb0ef55af15";
const PROMPT="0d2b7c62f6014b0313878af37d2e8fc6ce5bc311f24d94240012b2d8e0383c3c";
const VERSION="098cda19b333ddf6f0ef0a3de52232f1f8dcc5d54ea559eaf76e573c5ebad884";
// SHA256 of the reviewed CT Cloudflare account identifier (domain cf-account:).
const ACCOUNT="7caae03142e7e3263725909a4556235d484d3ef4006486aa462274dfd82b79d9";
const encoder=new TextEncoder();
const exact=(o,keys)=>o!==null&&typeof o==="object"&&!Array.isArray(o)&&Object.keys(o).length===keys.length&&keys.every(k=>Object.hasOwn(o,k));
const hash=x=>typeof x==="string"&&HASH.test(x);
async function sha(s){return Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256",encoder.encode(s))),b=>b.toString(16).padStart(2,"0")).join("");}
function decode(s,n){
  if(typeof s!=="string"||!B64.test(s)||s.length!==Math.ceil(n*8/6))return null;
  try{
    const raw=atob(s.replaceAll("-","+").replaceAll("_","/")+"=".repeat((4-s.length%4)%4));
    if(raw.length!==n||btoa(raw).replaceAll("+","-").replaceAll("/","_").replace(/=+$/,"")!==s)return null;
    return Uint8Array.from(raw,c=>c.charCodeAt(0));
  }catch{return null;}
}
export function signedModeConfigured(env){return env.ONE_SHOT_MODE!==undefined;}
export function activeAt(b,now){
  return Number.isSafeInteger(now)&&now>=b.issued_at_ms&&now<b.expires_at_ms;
}
export async function loadOneShot(env,now){
  if(env.ONE_SHOT_MODE!=="signed-v1"||env.ENABLE_INFERENCE!=="false"||env.ACCOUNT_PLAN_VERIFIED!=="UNVERIFIED")return null;
  const raw=env.ONE_SHOT_BINDING_JSON,pin=env.ONE_SHOT_BINDING_SHA256;
  if(typeof raw!=="string"||raw.length>4096||!hash(pin)||await sha(raw)!==pin)return null;
  let b;try{b=JSON.parse(raw);}catch{return null;}
  if(!exact(b,["schema","source_sha256","prompt_sha256","document_version_sha256","candidate_manifest_sha256","one_shot_id","account_sha256","free_attestation_sha256","free_native_hard_stop_verified","issued_at_ms","expires_at_ms","public_jwk"])||
    JSON.stringify(b)!==raw||b.schema!==1||b.source_sha256!==SOURCE||b.prompt_sha256!==PROMPT||b.document_version_sha256!==VERSION||
    !hash(b.candidate_manifest_sha256)||b.candidate_manifest_sha256!==env.ONE_SHOT_CANDIDATE_MANIFEST_SHA256||
    !hash(b.one_shot_id)||b.account_sha256!==ACCOUNT||!hash(b.free_attestation_sha256)||b.free_native_hard_stop_verified!==true||
    !Number.isSafeInteger(b.issued_at_ms)||!Number.isSafeInteger(b.expires_at_ms)||b.issued_at_ms<0||
    b.expires_at_ms-b.issued_at_ms<1||b.expires_at_ms-b.issued_at_ms>300000||!activeAt(b,now)||
    !exact(b.public_jwk,["kty","crv","x","y"])||b.public_jwk.kty!=="EC"||b.public_jwk.crv!=="P-256"||
    !decode(b.public_jwk.x,32)||!decode(b.public_jwk.y,32))return null;
  return Object.freeze({...b,binding_sha256:pin});
}
// Canonical message is UTF-8 JSON of this domain-separated array (no whitespace).
export function signedMessage(b){
  return JSON.stringify(["VietLawOpen/one-shot/v1","POST","/summarize",b.binding_sha256,b.candidate_manifest_sha256,b.one_shot_id,b.source_sha256,b.prompt_sha256,b.document_version_sha256,b.issued_at_ms,b.expires_at_ms]);
}
export async function verifyOneShot(b,signature,now){
  if(!b||!activeAt(b,now))return false;
  const bytes=decode(signature,64);if(!bytes)return false;
  try{
    const key=await crypto.subtle.importKey("jwk",b.public_jwk,{name:"ECDSA",namedCurve:"P-256"},false,["verify"]);
    return await crypto.subtle.verify({name:"ECDSA",hash:"SHA-256"},key,bytes,encoder.encode(signedMessage(b)));
  }catch{return false;}
}

// A private signed-request response can report only the reached control-flow
// stage. It certifies neither a historical ledger nor provider usage.
export const DEFERRED_STAGES=Object.freeze(["BEFORE_RESERVATION","RESERVATION_UNCONFIRMED","RESERVED_BEFORE_AI","AI_OR_RESULT_UNCONFIRMED","FINISH_UNCONFIRMED"]);
