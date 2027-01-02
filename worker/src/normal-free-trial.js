// Exact owner-approved normal Free internal trial. Explicit version control
// absent means OFF; ordinary numeric meter and consumed NQ110 remain separate.
import {verifyFreeProviderHardStopReceipt} from "./free-provider-hard-stop.js";
import {TRIAL_POLICY,TRIAL_MANIFEST,TRIAL_SOURCE,TRIAL_VERSION,TRIAL_PROMPT,
  NORMAL_TRIAL_ADMITTED} from "./normal-trial-admitted.js";

export const NORMAL_TRIAL_MODE="ND466_NORMAL_FREE_TRIAL_V1";
export const TRIAL_ACCOUNT="7caae03142e7e3263725909a4556235d484d3ef4006486aa462274dfd82b79d9";
export const TRIAL_MODEL="@cf/aisingapore/gemma-sea-lion-v4-27b-it";
export const TRIAL_WORKER="vietlawopen-summary";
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

export function normalTrialConfigured(env){return env.NORMAL_FREE_TRIAL_MODE!==undefined;}
export function normalTrialModeValid(env){
  return env.NORMAL_FREE_TRIAL_MODE===NORMAL_TRIAL_MODE && env.ENABLE_INFERENCE==="false" &&
    env.ACCOUNT_PLAN_VERIFIED==="UNVERIFIED" && env.ONE_SHOT_MODE===undefined && env.RECEIPT_MODE===undefined &&
    env.ACCOUNT_FREE_PROOF_JSON===undefined &&
    typeof env.ADMIN_BEARER_SECRET==="string"&&SECRET.test(env.ADMIN_BEARER_SECRET)&&
    typeof env.INTERNAL_BEARER_SECRET==="string"&&SECRET.test(env.INTERNAL_BEARER_SECRET)&&
    env.ADMIN_BEARER_SECRET!==env.INTERNAL_BEARER_SECRET;
}
export function parseNormalTrialRequest(raw){
  if(typeof raw!=="string"||raw.length>4096)return null;
  try{
    const o=JSON.parse(raw);
    return exact(o,["source_sha256","receipt_raw","receipt_signature"])&&JSON.stringify(o)===raw&&
      o.source_sha256===TRIAL_SOURCE&&typeof o.receipt_raw==="string"&&o.receipt_raw.length<=3500&&
      typeof o.receipt_signature==="string"&&o.receipt_signature.length===86 ? o:null;
  }catch{return null;}
}
export function normalTrialActive(plan,now){
  if(!plan||!time(now)||!time(plan.plan_observed_at_ms)||!time(plan.expires_at_ms)||
    now<plan.plan_observed_at_ms||now>=plan.expires_at_ms||day(now)!==day(plan.plan_observed_at_ms))return false;
  return Date.parse(day(now)+"T00:00:00Z")+86400000-now>120000;
}
export async function loadNormalTrial(env,request,now){
  try{
    if(!normalTrialModeValid(env)||!time(now)||!request||request.source_sha256!==TRIAL_SOURCE||
       !uuid(env.CF_VERSION_METADATA?.id))return null;
    const raw=env.NORMAL_FREE_TRIAL_CONTROL_JSON,pin=env.NORMAL_FREE_TRIAL_CONTROL_SHA256;
    if(typeof raw!=="string"||raw.length>3500||!hash(pin)||await sha(raw)!==pin)return null;
    const c=JSON.parse(raw);
    if(!exact(c,["schema","reviewed","account_sha256","worker","model","policy_sha256","candidate_manifest_sha256",
       "worker_release_sha256","source_sha256","prompt_sha256","document_version_sha256",
       "admin_public_jwk","admin_public_jwk_sha256"])||JSON.stringify(c)!==raw||
       c.schema!==1||c.reviewed!==true||c.account_sha256!==TRIAL_ACCOUNT||c.worker!==TRIAL_WORKER||c.model!==TRIAL_MODEL||
       c.policy_sha256!==TRIAL_POLICY||c.candidate_manifest_sha256!==TRIAL_MANIFEST||
       c.source_sha256!==TRIAL_SOURCE||c.prompt_sha256!==TRIAL_PROMPT||c.document_version_sha256!==TRIAL_VERSION||
       !hash(c.worker_release_sha256)||!hash(c.admin_public_jwk_sha256))return null;
    // Deployment UUID is an independent ADMIN-signed authoritative observation
    // (the controller separately verifies official active deployment); Worker
    // version UUID is independently known from the runtime metadata binding.
    // Neither an unsigned request nor the caller decides other trusted pins.
    const observed=JSON.parse(request.receipt_raw);
    if(!uuid(observed.worker_deployment_id)||observed.worker_version_id!==env.CF_VERSION_METADATA.id)return null;
    const trust=Object.freeze({worker_deployment_id:observed.worker_deployment_id,
      worker_version_id:env.CF_VERSION_METADATA.id,worker_release_sha256:c.worker_release_sha256,
      policy_sha256:c.policy_sha256,candidate_manifest_sha256:c.candidate_manifest_sha256,
      document_version_sha256:c.document_version_sha256,source_sha256:c.source_sha256,prompt_sha256:c.prompt_sha256,
      plan_evidence_sha256:observed.plan_evidence_sha256,admin_public_jwk:c.admin_public_jwk,
      admin_public_jwk_sha256:c.admin_public_jwk_sha256});
    // plan_evidence SHA is also an ADMIN-signed observation, never a native
    // numeric usage meter. No placeholder numeric proof or account-zero claim.
    const plan=await verifyFreeProviderHardStopReceipt(request.receipt_raw,request.receipt_signature,trust,now);
    if(!plan||!normalTrialActive(plan,Date.now()))return null;
    return Object.freeze({control:c,trust,plan,admitted:NORMAL_TRIAL_ADMITTED});
  }catch{return null;}
}
