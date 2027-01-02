// Exact owner-approved normal Free internal trial. Explicit version control
// absent means OFF; ordinary numeric and consumed NQ110 remain separate.
// The alternate signed mode is application-level P-256 authorization, not a
// Cloudflare-issued identity. Existing bearer secrets remain private DO-only.
import {verifyFreeProviderHardStopReceipt} from "./free-provider-hard-stop.js";
import {TRIAL_POLICY,TRIAL_MANIFEST,TRIAL_SOURCE,TRIAL_VERSION,TRIAL_PROMPT,TRIAL_ANCHOR,
  NORMAL_TRIAL_ADMITTED} from "./normal-trial-admitted.js";

export const NORMAL_TRIAL_MODE="ND466_NORMAL_FREE_TRIAL_V1";
export const SIGNED_NORMAL_TRIAL_MODE="ND466_NORMAL_FREE_SIGNED_TRIAL_V1";
export const TRIAL_ACCOUNT="7caae03142e7e3263725909a4556235d484d3ef4006486aa462274dfd82b79d9";
export const TRIAL_MODEL="@cf/aisingapore/gemma-sea-lion-v4-27b-it";
export const TRIAL_WORKER="vietlawopen-summary";
export const TRIAL_ORIGIN="https://vietlawopen-summary.cthungdiep.workers.dev";
const QUOTA_HASH="11259857f451406490e5561fd50e1662ea170dcfce5a73cc2cd407ea0853cbed";
const HASH=/^[0-9a-f]{64}$/;
const UUID=/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const SECRET=/^[A-Za-z0-9_-]{43,128}$/;
const encoder=new TextEncoder();
const exact=(o,keys)=>o!==null&&typeof o==="object"&&!Array.isArray(o)&&
  Object.keys(o).length===keys.length&&keys.every(k=>Object.hasOwn(o,k));
const hash=s=>typeof s==="string"&&HASH.test(s);
const uuid=s=>typeof s==="string"&&UUID.test(s);
const time=t=>Number.isSafeInteger(t)&&t>=0&&t<=253402300799999;
const day=t=>new Date(t).toISOString().slice(0,10);
async function sha(s){return Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256",encoder.encode(s))),b=>b.toString(16).padStart(2,"0")).join("");}
const signature=s=>typeof s==="string"&&/^[A-Za-z0-9_-]{86}$/.test(s);
function signatureBytes(s){
  if(!signature(s))return null;
  try{const raw=atob(s.replace(/-/g,"+").replace(/_/g,"/")+"==");
    if(raw.length!==64||btoa(raw).replace(/\+/g,"-").replace(/\//g,"_").replace(/=+$/,"")!==s)return null;
    return Uint8Array.from(raw,c=>c.charCodeAt(0));}catch{return null;}
}
function coordinate(s){
  if(typeof s!=="string"||!/^[A-Za-z0-9_-]{43}$/.test(s))return false;
  try{const b=atob(s.replace(/-/g,"+").replace(/_/g,"/")+"=");return b.length===32&&btoa(b).replace(/\+/g,"-").replace(/\//g,"_").replace(/=+$/,"")===s;}catch{return false;}
}
async function validJwk(jwk,pin){
  if(!hash(pin)||!exact(jwk,["kty","crv","x","y"])||jwk.kty!=="EC"||jwk.crv!=="P-256"||
     ![jwk.x,jwk.y].every(coordinate)||await sha(JSON.stringify(jwk))!==pin)return false;
  try{await crypto.subtle.importKey("jwk",jwk,{name:"ECDSA",namedCurve:"P-256"},false,["verify"]);return true;}catch{return false;}
}

export function normalTrialConfigured(env){return env.NORMAL_FREE_TRIAL_MODE!==undefined;}
export function signedNormalTrial(env){return env.NORMAL_FREE_TRIAL_MODE===SIGNED_NORMAL_TRIAL_MODE;}
export function normalTrialModeValid(env){
  return (env.NORMAL_FREE_TRIAL_MODE===NORMAL_TRIAL_MODE||signedNormalTrial(env)) &&
    env.ENABLE_INFERENCE==="false" && env.ACCOUNT_PLAN_VERIFIED==="UNVERIFIED" &&
    env.ONE_SHOT_MODE===undefined && env.RECEIPT_MODE===undefined &&
    env.ACCOUNT_FREE_PROOF_JSON===undefined &&
    typeof env.ADMIN_BEARER_SECRET==="string"&&SECRET.test(env.ADMIN_BEARER_SECRET)&&
    typeof env.INTERNAL_BEARER_SECRET==="string"&&SECRET.test(env.INTERNAL_BEARER_SECRET)&&
    env.ADMIN_BEARER_SECRET!==env.INTERNAL_BEARER_SECRET;
}
export function parseNormalTrialRequest(raw,signed=false){
  if(typeof raw!=="string"||raw.length>(signed?6144:4096))return null;
  try{
    const o=JSON.parse(raw);
    if(!exact(o,signed?["source_sha256","receipt_raw","receipt_signature","connector_readback_raw","internal_signature"]:
      ["source_sha256","receipt_raw","receipt_signature"])||JSON.stringify(o)!==raw||
      o.source_sha256!==TRIAL_SOURCE||typeof o.receipt_raw!=="string"||o.receipt_raw.length>3500||
      typeof o.receipt_signature!=="string"||o.receipt_signature.length!==86)return null;
    if(signed&&(typeof o.connector_readback_raw!=="string"||o.connector_readback_raw.length>2000||
      !signature(o.receipt_signature)||!signature(o.internal_signature)))return null;
    return o;
  }catch{return null;}
}
export function normalTrialActive(plan,now){
  if(!plan||!time(now)||!time(plan.plan_observed_at_ms)||!time(plan.expires_at_ms)||
    now<plan.plan_observed_at_ms||now>=plan.expires_at_ms||day(now)!==day(plan.plan_observed_at_ms))return false;
  return Date.parse(day(now)+"T00:00:00Z")+86400000-now>120000;
}
async function control(raw,pin,signed){
  if(typeof raw!=="string"||raw.length>3500||!hash(pin)||await sha(raw)!==pin)return null;
  const c=JSON.parse(raw);
  const keys=["schema","reviewed","account_sha256","worker","model","policy_sha256","candidate_manifest_sha256",
    "worker_release_sha256","source_sha256","prompt_sha256","document_version_sha256",
    "admin_public_jwk","admin_public_jwk_sha256"];
  if(signed)keys.push("internal_public_jwk","internal_public_jwk_sha256");
  if(!exact(c,keys)||JSON.stringify(c)!==raw||c.schema!==1||c.reviewed!==true||c.account_sha256!==TRIAL_ACCOUNT||
     c.worker!==TRIAL_WORKER||c.model!==TRIAL_MODEL||c.policy_sha256!==TRIAL_POLICY||c.candidate_manifest_sha256!==TRIAL_MANIFEST||
     c.source_sha256!==TRIAL_SOURCE||c.prompt_sha256!==TRIAL_PROMPT||c.document_version_sha256!==TRIAL_VERSION||
     !hash(c.worker_release_sha256)||!hash(c.admin_public_jwk_sha256))return null;
  if(signed&&(!await validJwk(c.admin_public_jwk,c.admin_public_jwk_sha256)||
     !await validJwk(c.internal_public_jwk,c.internal_public_jwk_sha256)||
     (c.internal_public_jwk_sha256===c.admin_public_jwk_sha256||
      (c.internal_public_jwk.x===c.admin_public_jwk.x&&c.internal_public_jwk.y===c.admin_public_jwk.y))))return null;
  return c;
}
function makeTrust(c,version,deployment,evidence){
  return Object.freeze({worker_deployment_id:deployment,worker_version_id:version,worker_release_sha256:c.worker_release_sha256,
    policy_sha256:c.policy_sha256,candidate_manifest_sha256:c.candidate_manifest_sha256,
    document_version_sha256:c.document_version_sha256,source_sha256:c.source_sha256,prompt_sha256:c.prompt_sha256,
    plan_evidence_sha256:evidence,admin_public_jwk:c.admin_public_jwk,admin_public_jwk_sha256:c.admin_public_jwk_sha256});
}
// Exact canonical sanitized binding manifest. The operator hashes actual
// provider readback using these rows, not this expected value as evidence.
export async function signedNormalBindingManifestSha256(pin){
  if(!hash(pin))throw Error("CONTROL");
  return sha(JSON.stringify([
    ["ACCOUNT_PLAN_VERIFIED","plain_text","UNVERIFIED"],["ADMIN_BEARER_SECRET","secret_text"],["AI","ai"],
    ["CF_VERSION_METADATA","version_metadata"],["ENABLE_INFERENCE","plain_text","false"],["INTERNAL_BEARER_SECRET","secret_text"],
    ["NORMAL_FREE_TRIAL_CONTROL_JSON","plain_text","sha256:"+pin],["NORMAL_FREE_TRIAL_CONTROL_SHA256","plain_text",pin],
    ["NORMAL_FREE_TRIAL_MODE","plain_text",SIGNED_NORMAL_TRIAL_MODE],["QUOTA","durable_object_namespace","Quota",QUOTA_HASH]
  ]));
}
// Shared pure signed-mode preflight. Caller supplies actual native connector
// observation from separately trusted operator, never a fabricated GET or
// unauthenticated checkbox. ADMIN independently signs exact observation hash.
export async function loadSignedNormalAuthority(raw,pin,servingVersion,request,now){
  try{
    if(!time(now)||!uuid(servingVersion)||request?.source_sha256!==TRIAL_SOURCE||
      typeof request.connector_readback_raw!=="string"||request.connector_readback_raw.length>2000)return null;
    const c=await control(raw,pin,true);if(!c)return null;
    const evidence=JSON.parse(request.connector_readback_raw);
    if(JSON.stringify(evidence)!==request.connector_readback_raw||
       !exact(evidence,["schema","account_sha256","worker","model","worker_deployment_id","worker_version_id","worker_release_sha256",
         "control_sha256","traffic_percent","module_count","module_manifest_sha256","binding_count","binding_manifest_sha256",
         "usage_model","compatibility_date","main_module","compatibility_flag_count","mode","legacy_enable_inference","legacy_account_plan","native_binding_only",
         "quota_namespace_sha256","migration_tag","observed_at_ms"])||
       evidence.schema!=="VietLawOpen/ConnectorReadbackV1"||evidence.account_sha256!==TRIAL_ACCOUNT||
       evidence.worker!==TRIAL_WORKER||evidence.model!==TRIAL_MODEL||!uuid(evidence.worker_deployment_id)||
       evidence.worker_version_id!==servingVersion||evidence.worker_deployment_id===servingVersion||
       evidence.worker_release_sha256!==c.worker_release_sha256||evidence.control_sha256!==pin||evidence.traffic_percent!==100||
       evidence.module_count!==9||evidence.module_manifest_sha256!==c.worker_release_sha256||evidence.binding_count!==10||
       evidence.binding_manifest_sha256!==await signedNormalBindingManifestSha256(pin)||evidence.usage_model!=="standard"||
       evidence.compatibility_date!=="2026-12-30"||evidence.main_module!=="index.js"||evidence.compatibility_flag_count!==0||
       evidence.mode!==SIGNED_NORMAL_TRIAL_MODE||evidence.legacy_enable_inference!=="false"||
       evidence.legacy_account_plan!=="UNVERIFIED"||evidence.native_binding_only!==true||evidence.quota_namespace_sha256!==QUOTA_HASH||
       evidence.migration_tag!=="v1"||!time(evidence.observed_at_ms)||now<evidence.observed_at_ms||
       now-evidence.observed_at_ms>120000||day(now)!==day(evidence.observed_at_ms))return null;
    const evidenceHash=await sha(request.connector_readback_raw),observed=JSON.parse(request.receipt_raw);
    if(observed.plan_evidence_sha256!==evidenceHash||observed.worker_deployment_id!==evidence.worker_deployment_id||
       observed.worker_version_id!==servingVersion||!time(observed.issued_at_ms)||observed.issued_at_ms<evidence.observed_at_ms||
       !time(observed.expires_at_ms)||observed.expires_at_ms>evidence.observed_at_ms+120000)return null;
    const trust=makeTrust(c,servingVersion,evidence.worker_deployment_id,evidenceHash);
    const plan=await verifyFreeProviderHardStopReceipt(request.receipt_raw,request.receipt_signature,trust,now);
    if(!plan||!normalTrialActive(plan,Date.now()))return null;
    return Object.freeze({control:c,control_sha256:pin,trust,plan,readback_sha256:evidenceHash,
      readback_observed_at_ms:evidence.observed_at_ms,admitted:NORMAL_TRIAL_ADMITTED});
  }catch{return null;}
}
// Canonical immutable dispatch authorization; neither role alone may invoke.
export function signedNormalInternalMessage(scope,request){
  const c=scope.control,p=scope.plan,t=scope.trust;
  return JSON.stringify(["VietLawOpen/NormalFreeSignedTrialV1/INTERNAL","POST",TRIAL_ORIGIN,"/summarize",
    c.account_sha256,c.worker,c.model,t.worker_deployment_id,t.worker_version_id,c.worker_release_sha256,
    scope.control_sha256,c.policy_sha256,c.candidate_manifest_sha256,c.source_sha256,c.prompt_sha256,c.document_version_sha256,
    TRIAL_ANCHOR,TRIAL_PROMPT,c.internal_public_jwk_sha256,c.admin_public_jwk_sha256,
    p.receipt_sha256,request.receipt_signature,scope.readback_sha256,scope.readback_observed_at_ms,p.plan_observed_at_ms,p.expires_at_ms]);
}
export function signedNormalFresh(scope,now){
  return !!scope&&normalTrialActive(scope.plan,now)&&time(now)&&now>=scope.readback_observed_at_ms&&now-scope.readback_observed_at_ms<=120000;
}
export async function verifySignedNormalInternal(scope,request,now){
  if(!signedNormalFresh(scope,now))return false;
  const bytes=signatureBytes(request?.internal_signature);if(!bytes)return false;
  try{
    const key=await crypto.subtle.importKey("jwk",scope.control.internal_public_jwk,{name:"ECDSA",namedCurve:"P-256"},false,["verify"]);
    return await crypto.subtle.verify({name:"ECDSA",hash:"SHA-256"},key,bytes,encoder.encode(signedNormalInternalMessage(scope,request)));
  }catch{return false;}
}
export async function loadNormalTrial(env,request,now){
  try{
    if(!normalTrialModeValid(env)||!time(now)||!request||request.source_sha256!==TRIAL_SOURCE||
       !uuid(env.CF_VERSION_METADATA?.id))return null;
    const raw=env.NORMAL_FREE_TRIAL_CONTROL_JSON,pin=env.NORMAL_FREE_TRIAL_CONTROL_SHA256;
    if(signedNormalTrial(env)){
      const scope=await loadSignedNormalAuthority(raw,pin,env.CF_VERSION_METADATA.id,request,now);
      return scope&&await verifySignedNormalInternal(scope,request,Date.now())?scope:null;
    }
    const c=await control(raw,pin,false);if(!c)return null;
    const observed=JSON.parse(request.receipt_raw);
    if(!uuid(observed.worker_deployment_id)||observed.worker_version_id!==env.CF_VERSION_METADATA.id)return null;
    const trust=makeTrust(c,env.CF_VERSION_METADATA.id,observed.worker_deployment_id,observed.plan_evidence_sha256);
    const plan=await verifyFreeProviderHardStopReceipt(request.receipt_raw,request.receipt_signature,trust,now);
    if(!plan||!normalTrialActive(plan,Date.now()))return null;
    return Object.freeze({control:c,trust,plan,admitted:NORMAL_TRIAL_ADMITTED});
  }catch{return null;}
}
