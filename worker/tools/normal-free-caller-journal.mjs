// Source-only normal Free caller journal state machine. No transport, API,
// credentials, actual receipt authentication, AI invocation or runtime import.
// OFF by default; separately reviewed live markers never authorize transport.
import { open, lstat, realpath } from "node:fs/promises";
import { join, dirname, isAbsolute, relative, sep } from "node:path";
import { tmpdir } from "node:os";
import { createHash } from "node:crypto";
import { privateScratch, syncDirectory } from "./one-shot-caller-journal.mjs";

const MODE = "OFFLINE_NORMAL_FREE_JOURNAL";
const LIVE_MODE = "REVIEWED_NORMAL_FREE_TRIAL_JOURNAL";
const SIGNED_LIVE_MODE = "REVIEWED_SIGNED_NORMAL_FREE_TRIAL_JOURNAL";
const NQ54_FAILURE_STAGES=Object.freeze(["SOURCE_PIN_HOLD","RESERVATION_UNCONFIRMED","PRE_AI_LEASE_HOLD","PROVIDER_AUTH_HOLD","PROVIDER_QUOTA_HOLD","PROVIDER_RESULT_UNCONFIRMED","FINISH_UNCONFIRMED"]);
const POLICY = "FreeProviderHardStopV1";
const MODEL = "@cf/aisingapore/gemma-sea-lion-v4-27b-it";
const WORKER = "vietlawopen-summary";
const ACCOUNT = "7caae03142e7e3263725909a4556235d484d3ef4006486aa462274dfd82b79d9";
const OLD_SOURCE = "9be2e0fc53e46cc81c08e50a44674e48cc4c889eb71aefa9182fbcb0ef55af15";
const OLD_VERSION = "098cda19b333ddf6f0ef0a3de52232f1f8dcc5d54ea559eaf76e573c5ebad884";
const OLD_PROMPT = "0d2b7c62f6014b0313878af37d2e8fc6ce5bc311f24d94240012b2d8e0383c3c";
// Historical ND466 request was actually sent and held UNCERTAIN. Deny all its pins.
const HELD_ND466_SOURCE="b4a7e97755b4b0beb449a2cc34894c686044ba5ec8f6d334aefbf6ffd8eea421";
const HELD_ND466_VERSION="0b4c47386bef750d6f48f6f0b7d8f594d7f4721466191fab5c6371cbe9fab1e4";
const HELD_ND466_PROMPT="6a5028e7debc5c2757262cfc98ecf83fb9792a1682b9437c03de20c48b0daf84";
// NQ54 actual request reached REQUEST_STARTED then TRANSPORT_UNCONFIRMED. No replay even in fresh scratch.
const HELD_NQ54_SOURCE="5d84cd14ccf1555f61c7b8fd3d7a696984653f9677bea2d9150c420f19af83c2";
const HELD_NQ54_VERSION="995640e9c46d0061edcbe62306c7f2292d946a7b77d9bdb2703b1806774abf2f";
const HELD_NQ54_PROMPT="16f2e8646452e7a880c8f78f8978e6ea94a54539d4fd7e4829eed33f055cd176";
export const SIGNED_TRANSPORT_DETAILS=Object.freeze(["DNS_UNCONFIRMED","CONNECT_TIMEOUT","CONNECT_REFUSED","TLS_UNCONFIRMED","SOCKET_UNCONFIRMED","RESPONSE_TIMEOUT","ABORTED_OR_TIMEOUT","OTHER_UNCONFIRMED"]);
const HEX = /^[0-9a-f]{64}$/;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const MAX_TIME = 253402300799999;
const fields = [
  "schema","policy","attempt_id","account_sha256","worker","model","worker_release_sha256",
  "worker_version_id","worker_deployment_id","policy_sha256","candidate_manifest_sha256",
  "document_version_sha256","source_sha256","prompt_sha256","anchor","prompt_token_bound",
  "plan_receipt_sha256","plan_observed_at_ms","expires_at_ms",
];
const pins = ["worker_version_id","worker_deployment_id","worker_release_sha256","policy_sha256",
  "candidate_manifest_sha256","source_sha256","prompt_sha256","document_version_sha256",
  "anchor","model","plan_receipt_sha256"];
const terminalFields = ["receipt_kind","http_status","status","binding_sha256",...pins,
  "reservation_id","provider_receipt_id","reserved_project_neurons","prompt_tokens",
  "completion_tokens","bullet_count","draft_sha256"];
const exact = (o,keys)=>o!==null&&typeof o==="object"&&!Array.isArray(o)&&
  Object.keys(o).length===keys.length&&keys.every(k=>Object.hasOwn(o,k));
const hash = v=>typeof v==="string"&&HEX.test(v);
const uuid = v=>typeof v==="string"&&UUID.test(v);
const int = (v,a,b)=>Number.isSafeInteger(v)&&v>=a&&v<=b;
const time = v=>int(v,0,MAX_TIME);
const day = v=>new Date(v).toISOString().slice(0,10);
const sha = v=>createHash("sha256").update(v,"utf8").digest("hex");
const denied = phase=>Object.freeze({phase,transport_authorized:false,dispatch_authorized:false});

function snapshot(o){
  if(!exact(o,fields))throw Error("NORMAL_JOURNAL_BINDING_INVALID");
  const b=Object.fromEntries(fields.map(k=>[k,o[k]]));
  if(b.schema!=="NormalFreeCallerJournalV1"||b.policy!==POLICY||b.account_sha256!==ACCOUNT||
     b.worker!==WORKER||b.model!==MODEL||!hash(b.attempt_id)||b.attempt_id!==b.prompt_sha256||
     !["worker_release_sha256","policy_sha256","candidate_manifest_sha256","document_version_sha256",
       "source_sha256","prompt_sha256","plan_receipt_sha256"].every(k=>hash(b[k]))||
     !uuid(b.worker_version_id)||!uuid(b.worker_deployment_id)||b.worker_version_id===b.worker_deployment_id||
     b.source_sha256===OLD_SOURCE||b.document_version_sha256===OLD_VERSION||b.prompt_sha256===OLD_PROMPT||
     b.source_sha256===HELD_ND466_SOURCE||b.document_version_sha256===HELD_ND466_VERSION||b.prompt_sha256===HELD_ND466_PROMPT||
     b.source_sha256===HELD_NQ54_SOURCE||b.document_version_sha256===HELD_NQ54_VERSION||b.prompt_sha256===HELD_NQ54_PROMPT||
     typeof b.anchor!=="string"||!(/^[A-Za-z0-9_-]{1,128}$/).test(b.anchor)||
     !int(b.prompt_token_bound,1,1500)||!time(b.plan_observed_at_ms)||!time(b.expires_at_ms)||
     b.expires_at_ms<=b.plan_observed_at_ms||b.expires_at_ms-b.plan_observed_at_ms>300000||
     day(b.plan_observed_at_ms)!==day(b.expires_at_ms))throw Error("NORMAL_JOURNAL_BINDING_INVALID");
  return Object.freeze(b);
}
export function normalJournalBindingSha256(binding){
  return sha(JSON.stringify(["VietLawOpen/normal-free-journal/v1",snapshot(binding)]));
}
const active=(b,now)=>time(now)&&now>=b.plan_observed_at_ms&&now<b.expires_at_ms&&day(now)===day(b.plan_observed_at_ms);

function checkedMetadata(value,b,pin){
  if(!exact(value,terminalFields))return null;
  const v=Object.fromEntries(terminalFields.map(k=>[k,value[k]]));
  if(v.receipt_kind!=="NORMAL_FREE_DRAFT"||v.http_status!==200||v.status!=="DraftUnverified"||
     v.binding_sha256!==pin||!pins.every(k=>v[k]===b[k])||
     v.reservation_id!==b.attempt_id||v.provider_receipt_id!==b.prompt_sha256||v.reserved_project_neurons!==160||
     !int(v.prompt_tokens,1,b.prompt_token_bound)||!int(v.completion_tokens,1,500)||
     Math.ceil((v.prompt_tokens*31876+v.completion_tokens*50488)/1000000)>160||
     !int(v.bullet_count,1,6)||!hash(v.draft_sha256))return null;
  return v;
}

/**
 * This tool records journal state only; even reviewed live-mode markers do not
 * authorize transport. The exact binding/pin must
 * come from separate trusted control plane, never a request; same private
 * directory must survive recovery. A future reviewed caller must authenticate
 * transport/result and independently validate the exact quote and receipt.
 * This module has no callback that could issue a request, even after READY.
 */
// Explicit trusted local cloud custody input; never an HTTP-supplied field.
// Actual persistence still depends on the selected authorized workspace; fsync
// and same-device owner-only paths are not perpetual provider storage proof.
async function assertCloudCustody(directory,custody){
  if(process.platform!=="linux"||!exact(custody,["workspaceRoot","privateRoot"])||
     ![custody.workspaceRoot,custody.privateRoot].every(x=>typeof x==="string"&&isAbsolute(x)))throw Error("CLOUD_JOURNAL_CUSTODY_HOLD");
  const [workspace,root,temp]=await Promise.all([realpath(custody.workspaceRoot),realpath(custody.privateRoot),realpath(tmpdir())]);
  const within=(outer,inner)=>{const r=relative(outer,inner);return r!==""&&!isAbsolute(r)&&r!==".."&&!r.startsWith(".."+sep);};
  if(workspace!==custody.workspaceRoot||root!==custody.privateRoot||root!==temp||!within(workspace,root)||!within(root,directory))
    throw Error("CLOUD_JOURNAL_CUSTODY_HOLD");
  const [w,r,d]=await Promise.all([lstat(workspace),lstat(root),lstat(directory)]),uid=process.getuid();
  if(![w,r,d].every(x=>x.isDirectory()&&!x.isSymbolicLink()&&x.uid===uid&&x.dev===w.dev)||
     (r.mode&0o077)!==0||(d.mode&0o077)!==0)throw Error("CLOUD_JOURNAL_CUSTODY_HOLD");
  await syncDirectory(root);await syncDirectory(directory);
}
export async function openNormalFreeJournal({mode,directory,binding,expectedBindingSha256,clock=Date.now,cloudCustody}={}){
  if(mode!==MODE&&mode!==LIVE_MODE&&mode!==SIGNED_LIVE_MODE)throw Error("NORMAL_JOURNAL_OFF");
  const controlMode=mode===SIGNED_LIVE_MODE?"LIVE_SIGNED_VERIFIED":mode===LIVE_MODE?"LIVE_VERIFIED":"OFFLINE_VERIFIED";
  const b=snapshot(binding), pin=normalJournalBindingSha256(b);
  if(!hash(expectedBindingSha256)||pin!==expectedBindingSha256||!active(b,clock()))
    throw Error("NORMAL_JOURNAL_BINDING_HOLD");
  const root=await privateScratch(directory);
  if(mode===SIGNED_LIVE_MODE&&process.platform!=="win32")await assertCloudCustody(root,cloudCustody);
  const path=join(root,b.attempt_id+".jsonl");
  const handle=await open(path,"wx",0o600).catch(()=>{throw Error("NORMAL_JOURNAL_EXISTING_HOLD");});
  let state="CREATING";
  async function append(phase,extra={}){
    const now=clock();
    if(!time(now))throw Error("NORMAL_JOURNAL_CLOCK_HOLD");
    const line=JSON.stringify({attempt_id:b.attempt_id,binding_sha256:pin,phase,utc:new Date(now).toISOString(),...extra})+"\n";
    const {bytesWritten}=await handle.write(line,null,"utf8");
    if(bytesWritten!==Buffer.byteLength(line))throw Error("NORMAL_JOURNAL_PARTIAL_HOLD");
    await handle.sync();
  }
  async function appendUncertain(observation){
    // Only closed, coarse observation classes. Never persist body, URL, header,
    // exception message, credential or provider content as an error detail.
    let safe={};
    if(mode===SIGNED_LIVE_MODE&&(exact(observation,["transport_class","http_status"])||exact(observation,["transport_class","http_status","authenticated_stage"])||exact(observation,["transport_class","http_status","transport_detail"]))){
      const {transport_class:c,http_status:h}=observation;
      if((["PRE_SEND_HOLD","TRANSPORT_UNCONFIRMED"].includes(c)&&h===null)||
         (c==="HTTP_NON_SUCCESS"&&int(h,100,599)&&h!==200)||
         (c==="HTTP_200_RECEIPT_UNCONFIRMED"&&h===200)){
        safe={transport_class:c,http_status:h};
        if(c==="HTTP_NON_SUCCESS"&&h===503&&NQ54_FAILURE_STAGES.includes(observation.authenticated_stage))safe.authenticated_stage=observation.authenticated_stage;
        if(c==="TRANSPORT_UNCONFIRMED"&&h===null&&SIGNED_TRANSPORT_DETAILS.includes(observation.transport_detail))safe.transport_detail=observation.transport_detail;
      }
    }
    try{await append("UNCERTAIN",{reason:"REQUEST_OR_RECEIPT_UNCONFIRMED",...safe});}
    catch{/* existing REQUEST_STARTED marker remains a hold */}
    state="HELD";
    return denied("UNCERTAIN");
  }
  try{
    await append("READY",{policy:POLICY,worker_version_id:b.worker_version_id,
      worker_deployment_id:b.worker_deployment_id,source_sha256:b.source_sha256,
      prompt_sha256:b.prompt_sha256,plan_receipt_sha256:b.plan_receipt_sha256});
    await syncDirectory(dirname(path));
    state="READY";
  }catch{await handle.close();throw Error("NORMAL_JOURNAL_CREATE_HOLD");}
  return Object.freeze({
    ready:denied("READY"),
    async markRequestStarted(preflight){
      if(state!=="READY")throw Error("NORMAL_JOURNAL_STATE_HOLD");
      const keys=["control","binding_sha256","worker_version_id","worker_deployment_id","plan_receipt_sha256"];
      if(!exact(preflight,keys)||preflight.control!==controlMode||preflight.binding_sha256!==pin||
         !keys.slice(2).every(k=>preflight[k]===b[k])||!active(b,clock())){
        state="HELD";throw Error("NORMAL_JOURNAL_PREFLIGHT_HOLD");
      }
      state="STARTING";
      try{await append("REQUEST_STARTED");state="STARTED";return denied("REQUEST_STARTED");}
      catch{state="HELD";throw Error("NORMAL_JOURNAL_START_HOLD");}
    },
    async recordValidatedReceipt(metadata){
      if(state!=="STARTED")throw Error("NORMAL_JOURNAL_STATE_HOLD");
      state="TERMINATING";
      try{
        const safe=checkedMetadata(metadata,b,pin);
        if(!safe||!active(b,clock()))return await appendUncertain();
        await append("RECEIPT_VALIDATED",safe);state="TERMINAL";
        return denied("RECEIPT_VALIDATED");
      }catch{return await appendUncertain();}
    },
    async recordUncertain(observation){
      if(state!=="STARTED")throw Error("NORMAL_JOURNAL_STATE_HOLD");
      state="TERMINATING";return await appendUncertain(observation);
    },
    async close(){
      if(state==="CLOSED")return;
      if(state==="STARTING"||state==="TERMINATING")throw Error("NORMAL_JOURNAL_STATE_HOLD");
      if(state==="STARTED"){state="TERMINATING";await appendUncertain();}
      state="CLOSED";await handle.close();
    },
  });
}
