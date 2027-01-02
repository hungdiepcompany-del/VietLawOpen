// Protected controller adapter: explicit authorized mode only, no default
// execution/CLI, no deployment/admin key creation, no source or token logging.
// Caller must independently prove protected custody and approved immutable release.
import {open} from "node:fs/promises";
import {join} from "node:path";
import {createHash} from "node:crypto";
import {openNormalFreeJournal,normalJournalBindingSha256} from "./normal-free-caller-journal.mjs";
import {privateScratch,syncDirectory} from "./one-shot-caller-journal.mjs";
import {verifyFreeProviderHardStopReceipt} from "../src/free-provider-hard-stop.js";
import {TRIAL_SOURCE,TRIAL_VERSION,TRIAL_PROMPT,TRIAL_ANCHOR,TRIAL_POLICY,TRIAL_MANIFEST,TRIAL_PROMPT_BOUND,
  NORMAL_TRIAL_ADMITTED} from "../src/normal-trial-admitted.js";
import {NORMAL_TRIAL_MODE,TRIAL_ACCOUNT,TRIAL_MODEL,TRIAL_WORKER,normalTrialActive,loadSignedNormalAuthority,signedNormalFresh,
  signedNormalInternalMessage,verifySignedNormalInternal,TRIAL_FAILURE_STAGES} from "../src/normal-free-trial.js";

const MODE="AUTHORIZED_ND466_NORMAL_TRIAL_V1";
// No live signed candidate is authorized after the consumed NQ54 attempt.
const SIGNED_TRIAL_APPROVED=false;
const SIGNED_TRIAL_MODE=null; // future exact separately reviewed mode only
// Closed cause classification only. Do not inspect/log exception messages,
// URLs, host/IP, headers, socket objects, response body or arbitrary codes.
export function signedTransportDetail(error){
  const code=error?.cause?.code??error?.code;
  if(error?.name==="AbortError"||error?.name==="TimeoutError"||code==="ABORT_ERR")return "ABORTED_OR_TIMEOUT";
  if(["ENOTFOUND","EAI_AGAIN"].includes(code))return "DNS_UNCONFIRMED";
  if(["UND_ERR_CONNECT_TIMEOUT","ETIMEDOUT"].includes(code))return "CONNECT_TIMEOUT";
  if(code==="ECONNREFUSED")return "CONNECT_REFUSED";
  if(["ERR_TLS_CERT_ALTNAME_INVALID","UNABLE_TO_VERIFY_LEAF_SIGNATURE","DEPTH_ZERO_SELF_SIGNED_CERT","CERT_HAS_EXPIRED","ERR_TLS_CERT_SIGNATURE_ALGORITHM_UNSUPPORTED"].includes(code))return "TLS_UNCONFIRMED";
  if(["UND_ERR_SOCKET","ECONNRESET","EPIPE"].includes(code))return "SOCKET_UNCONFIRMED";
  if(["UND_ERR_HEADERS_TIMEOUT","UND_ERR_BODY_TIMEOUT"].includes(code))return "RESPONSE_TIMEOUT";
  return "OTHER_UNCONFIRMED";
}
const URL="https://vietlawopen-summary.cthungdiep.workers.dev/summarize";
const HASH=/^[0-9a-f]{64}$/;
const ID=/^[0-9a-f]{32}$/;
const SECRET=/^[A-Za-z0-9_-]{43,128}$/;
const sha=s=>createHash("sha256").update(s,"utf8").digest("hex");
const exact=(o,keys)=>o!==null&&typeof o==="object"&&!Array.isArray(o)&&
  Object.keys(o).length===keys.length&&keys.every(k=>Object.hasOwn(o,k));
const int=(x,min,max)=>Number.isSafeInteger(x)&&x>=min&&x<=max;
async function boundedJson(response,expected,cap,canonical=false){
  if(!response||response.status!==200||response.url!==expected||response.redirected!==false||
    !/^application\/json(?:\s*;\s*charset=utf-8)?$/i.test(response.headers?.get("content-type")??"")||
    !response.body?.getReader)throw Error("NORMAL_CONTROLLER_RESPONSE_HOLD");
  const declared=response.headers.get("content-length");
  if(declared!==null&&(!/^\d+$/.test(declared)||Number(declared)>cap))throw Error("NORMAL_CONTROLLER_SIZE_HOLD");
  const reader=response.body.getReader();const pieces=[];let total=0;
  try{
    for(;;){const {done,value}=await reader.read();if(done)break;
      if(!(value instanceof Uint8Array)||value.byteLength>cap-total)throw Error("NORMAL_CONTROLLER_SIZE_HOLD");
      total+=value.byteLength;pieces.push(Buffer.from(value));}
    const raw=new TextDecoder("utf-8",{fatal:true,ignoreBOM:true}).decode(Buffer.concat(pieces,total));
    const value=JSON.parse(raw);
    if(canonical&&JSON.stringify(value)!==raw)throw Error("NORMAL_CONTROLLER_SCHEMA_HOLD");
    return value;
  }catch{void reader.cancel().catch(()=>{});throw Error("NORMAL_CONTROLLER_RESPONSE_HOLD");}
  finally{reader.releaseLock();}
}
async function activeRelease(fetcher,accountId,apiToken,b,controlRaw,signal){
  const root="https://api.cloudflare.com/client/v4/accounts/"+accountId+"/workers/scripts/"+TRIAL_WORKER;
  const read=async(url,cap=128*1024)=>{
    const v=await boundedJson(await fetcher(url,{method:"GET",redirect:"error",signal,
      headers:{authorization:"Bearer "+apiToken,accept:"application/json"}}),url,cap);
    if(v?.success!==true)throw Error("NORMAL_CONTROLLER_PROVIDER_READ_HOLD");return v.result;};
  const deploy=(await read(root+"/deployments"))?.deployments?.[0];
  if(deploy?.id!==b.worker_deployment_id||!Array.isArray(deploy.versions)||deploy.versions.length!==1||
     deploy.versions[0].version_id!==b.worker_version_id||deploy.versions[0].percentage!==100)
    throw Error("NORMAL_CONTROLLER_DEPLOYMENT_HOLD");
  const exactUrl="https://api.cloudflare.com/client/v4/accounts/"+accountId+"/workers/workers/"+TRIAL_WORKER+"/versions/"+b.worker_version_id+"?include=modules";
  const version=await read(exactUrl,512*1024),bindings=version?.bindings;
  const expected={AI:"ai",QUOTA:"durable_object_namespace",ADMIN_BEARER_SECRET:"secret_text",
    INTERNAL_BEARER_SECRET:"secret_text",ENABLE_INFERENCE:"plain_text",ACCOUNT_PLAN_VERIFIED:"plain_text",
    NORMAL_FREE_TRIAL_MODE:"plain_text",NORMAL_FREE_TRIAL_CONTROL_JSON:"plain_text",
    NORMAL_FREE_TRIAL_CONTROL_SHA256:"plain_text",CF_VERSION_METADATA:"version_metadata"};
  if(version?.id!==b.worker_version_id||!Array.isArray(bindings)||bindings.length!==Object.keys(expected).length)
    throw Error("NORMAL_CONTROLLER_VERSION_HOLD");
  const by=new Map(bindings.map(x=>[x.name,x]));
  if(by.size!==bindings.length||Object.keys(expected).some(k=>by.get(k)?.type!==expected[k])||
     by.get("ENABLE_INFERENCE").text!=="false"||by.get("ACCOUNT_PLAN_VERIFIED").text!=="UNVERIFIED"||
     by.get("NORMAL_FREE_TRIAL_MODE").text!==NORMAL_TRIAL_MODE||
     by.get("NORMAL_FREE_TRIAL_CONTROL_JSON").text!==controlRaw||
     by.get("NORMAL_FREE_TRIAL_CONTROL_SHA256").text!==sha(controlRaw)||
     by.get("QUOTA").class_name!=="Quota"||typeof by.get("QUOTA").namespace_id!=="string"||
     sha("cf-do-namespace:"+by.get("QUOTA").namespace_id)!=="11259857f451406490e5561fd50e1662ea170dcfce5a73cc2cd407ea0853cbed"||
     version.usage_model!=="standard"||version.compatibility_date!=="2026-12-30"||version.main_module!=="index.js"||version.migration_tag!=="v1")
    throw Error("NORMAL_CONTROLLER_BINDINGS_HOLD");
  // Exact bytes from the authoritative selected version; do not trust a
  // release hash merely echoed in its own config. Sorted manifest LF rows.
  const names=["admitted.js","free-provider-hard-stop.js","free-provider-reservation-candidate.js","index.js",
    "normal-free-trial.js","normal-trial-admitted.js","one-shot.js","quota.js","receipt-read.js"];
  if(!Array.isArray(version.modules)||version.modules.length!==names.length)throw Error("NORMAL_CONTROLLER_MODULES_HOLD");
  const modules=new Map(version.modules.map(m=>[m.name,m]));
  if(modules.size!==names.length)throw Error("NORMAL_CONTROLLER_MODULES_HOLD");
  const manifest=names.map(name=>{const m=modules.get(name);
    if(!m||m.content_type!=="application/javascript+module"||typeof m.content_base64!=="string")throw Error("NORMAL_CONTROLLER_MODULES_HOLD");
    const bytes=Buffer.from(m.content_base64,"base64");
    if(bytes.toString("base64")!==m.content_base64||!bytes.length)throw Error("NORMAL_CONTROLLER_MODULES_HOLD");
    return name+" "+bytes.length+" "+createHash("sha256").update(bytes).digest("hex")+"\n";
  }).join("");
  if(sha(manifest)!==b.worker_release_sha256)throw Error("NORMAL_CONTROLLER_MODULES_HOLD");
}
function validatedDraft(v,b,pin){
  const keys=["status","source_sha256","prompt_sha256","document_version_sha256","anchor","model","provider_receipt_id",
    "reservation_id","reserved_project_neurons","policy_sha256","candidate_manifest_sha256","worker_release_sha256",
    "worker_version_id","worker_deployment_id","plan_receipt_sha256","draft","usage"];
  const match=["source_sha256","prompt_sha256","document_version_sha256","anchor","model","policy_sha256",
    "candidate_manifest_sha256","worker_release_sha256","worker_version_id","worker_deployment_id","plan_receipt_sha256"];
  if(!exact(v,keys)||v.status!=="DraftUnverified"||!match.every(k=>v[k]===b[k])||
     v.provider_receipt_id!==b.prompt_sha256||v.reservation_id!==b.attempt_id||v.reserved_project_neurons!==160||
     !exact(v.usage,["prompt_tokens","completion_tokens"])||!int(v.usage.prompt_tokens,1,b.prompt_token_bound)||
     !int(v.usage.completion_tokens,1,500)||Math.ceil((v.usage.prompt_tokens*31876+v.usage.completion_tokens*50488)/1_000_000)>160||
     !exact(v.draft,["bullets"])||!Array.isArray(v.draft.bullets)||!int(v.draft.bullets.length,1,6))
    throw Error("NORMAL_CONTROLLER_DRAFT_HOLD");
  const text=NORMAL_TRIAL_ADMITTED[TRIAL_SOURCE].text,body=JSON.stringify(v.draft);
  if(Buffer.byteLength(body)>4096||v.draft.bullets.some(x=>!exact(x,["text","anchor","exact_supporting_quote"])||
    typeof x.text!=="string"||!x.text.trim()||x.text.length>1024||x.anchor!==TRIAL_ANCHOR||
    typeof x.exact_supporting_quote!=="string"||!x.exact_supporting_quote.trim()||!text.includes(x.exact_supporting_quote)))
    throw Error("NORMAL_CONTROLLER_QUOTE_HOLD");
  return {body,metadata:{receipt_kind:"NORMAL_FREE_DRAFT",http_status:200,status:"DraftUnverified",binding_sha256:pin,
    ...Object.fromEntries(match.map(k=>[k,b[k]])),reservation_id:v.reservation_id,provider_receipt_id:v.provider_receipt_id,
    reserved_project_neurons:160,prompt_tokens:v.usage.prompt_tokens,completion_tokens:v.usage.completion_tokens,
    bullet_count:v.draft.bullets.length,draft_sha256:sha(body)}};
}
async function persistDraft(directory,b,body){
  const root=await privateScratch(directory),filename=join(root,b.attempt_id+".private-draft.json");
  const handle=await open(filename,"wx",0o600).catch(()=>{throw Error("NORMAL_CONTROLLER_DRAFT_HOLD");});
  try{const {bytesWritten}=await handle.write(body,null,"utf8");if(bytesWritten!==Buffer.byteLength(body))throw Error("NORMAL_CONTROLLER_DRAFT_HOLD");await handle.sync();}
  finally{await handle.close();}
  await syncDirectory(root);
}
export async function dispatchReviewedNormalTrial({mode,directory,binding,expectedBindingSha256,approvedPolicySha256,
  accountId,scopedApiToken,internalSecret,controlRaw,planReceiptRaw,planReceiptSignature,fetcher=fetch}={}){
  // Old ND466 bearer path is retired; no new bearer-based dispatch possible.
  if(mode===MODE)throw Error("ND466_CONTROLLER_RETIRED_NO_RETRY");
  if(mode!==MODE||approvedPolicySha256!==TRIAL_POLICY)throw Error("NORMAL_CONTROLLER_OFF");
  if(!ID.test(accountId??"")||sha("cf-account:"+accountId)!==TRIAL_ACCOUNT||
    typeof scopedApiToken!=="string"||!scopedApiToken||typeof internalSecret!=="string"||!SECRET.test(internalSecret)||
    typeof controlRaw!=="string"||typeof planReceiptRaw!=="string"||typeof fetcher!=="function")
    throw Error("NORMAL_CONTROLLER_CUSTODY_HOLD");
  const b=Object.freeze({...binding}),pin=normalJournalBindingSha256(b);
  if(pin!==expectedBindingSha256||b.source_sha256!==TRIAL_SOURCE||b.prompt_sha256!==TRIAL_PROMPT||
    b.document_version_sha256!==TRIAL_VERSION||b.anchor!==TRIAL_ANCHOR||
    b.policy_sha256!==TRIAL_POLICY||b.candidate_manifest_sha256!==TRIAL_MANIFEST||
    b.prompt_token_bound!==888||sha(planReceiptRaw)!==b.plan_receipt_sha256)
    throw Error("NORMAL_CONTROLLER_BINDING_HOLD");
  let c,plan;
  try{
    c=JSON.parse(controlRaw);plan=JSON.parse(planReceiptRaw);
    if(JSON.stringify(c)!==controlRaw||c.reviewed!==true||c.schema!==1||c.account_sha256!==TRIAL_ACCOUNT||
      c.worker!==TRIAL_WORKER||c.model!==TRIAL_MODEL||["policy_sha256","candidate_manifest_sha256","worker_release_sha256",
        "source_sha256","prompt_sha256","document_version_sha256"].some(k=>c[k]!==b[k])||
      plan.plan_observed_at_ms!==b.plan_observed_at_ms||plan.expires_at_ms!==b.expires_at_ms)throw Error("pins");
  }catch{throw Error("NORMAL_CONTROLLER_BINDING_HOLD");}
  const trust={worker_deployment_id:b.worker_deployment_id,worker_version_id:b.worker_version_id,
    worker_release_sha256:b.worker_release_sha256,policy_sha256:b.policy_sha256,
    candidate_manifest_sha256:b.candidate_manifest_sha256,document_version_sha256:b.document_version_sha256,
    source_sha256:b.source_sha256,prompt_sha256:b.prompt_sha256,plan_evidence_sha256:plan.plan_evidence_sha256,
    admin_public_jwk:c.admin_public_jwk,admin_public_jwk_sha256:c.admin_public_jwk_sha256};
  const verified=await verifyFreeProviderHardStopReceipt(planReceiptRaw,planReceiptSignature,trust,Date.now());
  if(!verified||!normalTrialActive(verified,Date.now()))throw Error("NORMAL_CONTROLLER_PLAN_HOLD");
  const ctl=new AbortController();
  const timer=setTimeout(()=>ctl.abort(),Math.min(120000,Math.max(1,verified.expires_at_ms-Date.now())));
  let j;
  try{
    // Verify official metadata in the same process before the single request.
    await activeRelease(fetcher,accountId,scopedApiToken,b,controlRaw,ctl.signal);
    if(ctl.signal.aborted||!normalTrialActive(verified,Date.now()))throw Error("NORMAL_CONTROLLER_PLAN_HOLD");
    j=await openNormalFreeJournal({mode:"REVIEWED_NORMAL_FREE_TRIAL_JOURNAL",directory,binding:b,expectedBindingSha256:pin});
    await j.markRequestStarted({control:"LIVE_VERIFIED",binding_sha256:pin,worker_version_id:b.worker_version_id,
      worker_deployment_id:b.worker_deployment_id,plan_receipt_sha256:b.plan_receipt_sha256});
    if(ctl.signal.aborted||!normalTrialActive(verified,Date.now()))throw Error("NORMAL_CONTROLLER_PLAN_HOLD");
    const resp=await fetcher(URL,{method:"POST",redirect:"error",signal:ctl.signal,headers:{
      "content-type":"application/json",authorization:"Bearer "+internalSecret},body:JSON.stringify({
      source_sha256:TRIAL_SOURCE,receipt_raw:planReceiptRaw,receipt_signature:planReceiptSignature})});
    const v=await boundedJson(resp,URL,8192,true);
    if(ctl.signal.aborted||!normalTrialActive(verified,Date.now()))throw Error("NORMAL_CONTROLLER_RECEIPT_HOLD");
    const valid=validatedDraft(v,b,pin);
    await persistDraft(directory,b,valid.body);
    const terminal=await j.recordValidatedReceipt(valid.metadata);
    if(terminal.phase!=="RECEIPT_VALIDATED")throw Error("NORMAL_CONTROLLER_RECEIPT_HOLD");
    return Object.freeze({...terminal,...valid.metadata});
  }catch{
    if(j)try{await j.recordUncertain();}catch{/* exclusive original journal remains hold */}
    throw Error("NORMAL_CONTROLLER_HOLD_NO_RETRY");
  }finally{clearTimeout(timer);ctl.abort();if(j)try{await j.close();}catch{throw Error("NORMAL_CONTROLLER_JOURNAL_CLOSE_HOLD");}}
}

// Reviewed alternate: no external bearer credential or fabricated API read.
// The separately authorized INTERNAL operator must supply a fresh actual
// connector readback; ADMIN independently attests its exact hash and Free plan.
// Only nonexportable INTERNAL key in private process memory signs the request.
export async function dispatchReviewedSignedNormalTrial({mode,directory,binding,expectedBindingSha256,approvedPolicySha256,
  controlRaw,expectedControlSha256,planReceiptRaw,planReceiptSignature,connectorReadbackRaw,internalPrivateKey,fetcher=fetch,cloudCustody}={}){
  if(mode==="AUTHORIZED_NQ54_SIGNED_NORMAL_TRIAL_V1")throw Error("NQ54_CONTROLLER_RETIRED_NO_RETRY");
  if(!SIGNED_TRIAL_APPROVED||typeof mode!=="string"||mode!==SIGNED_TRIAL_MODE||approvedPolicySha256!==TRIAL_POLICY)throw Error("SIGNED_CONTROLLER_OFF");
  if(typeof controlRaw!=="string"||sha(controlRaw)!==expectedControlSha256||
    typeof planReceiptRaw!=="string"||typeof planReceiptSignature!=="string"||typeof connectorReadbackRaw!=="string"||
    internalPrivateKey?.type!=="private"||internalPrivateKey.extractable!==false||internalPrivateKey.algorithm?.name!=="ECDSA"||
    internalPrivateKey.algorithm?.namedCurve!=="P-256"||internalPrivateKey.usages?.length!==1||internalPrivateKey.usages[0]!=="sign"||
    typeof fetcher!=="function")throw Error("SIGNED_CONTROLLER_CUSTODY_HOLD");
  const b=Object.freeze({...binding}),pin=normalJournalBindingSha256(b);
  if(pin!==expectedBindingSha256||b.source_sha256!==TRIAL_SOURCE||b.prompt_sha256!==TRIAL_PROMPT||
    b.document_version_sha256!==TRIAL_VERSION||b.anchor!==TRIAL_ANCHOR||b.policy_sha256!==TRIAL_POLICY||
    b.candidate_manifest_sha256!==TRIAL_MANIFEST||b.prompt_token_bound!==TRIAL_PROMPT_BOUND||sha(planReceiptRaw)!==b.plan_receipt_sha256)
    throw Error("SIGNED_CONTROLLER_BINDING_HOLD");
  const request={source_sha256:TRIAL_SOURCE,receipt_raw:planReceiptRaw,receipt_signature:planReceiptSignature,
    connector_readback_raw:connectorReadbackRaw};
  const scope=await loadSignedNormalAuthority(controlRaw,expectedControlSha256,b.worker_version_id,request,Date.now());
  if(!scope||!signedNormalFresh(scope,Date.now())||scope.trust.worker_deployment_id!==b.worker_deployment_id||
    scope.trust.worker_release_sha256!==b.worker_release_sha256||scope.plan.plan_observed_at_ms!==b.plan_observed_at_ms||
    scope.plan.expires_at_ms!==b.expires_at_ms)throw Error("SIGNED_CONTROLLER_PLAN_HOLD");
  const sign=await crypto.subtle.sign({name:"ECDSA",hash:"SHA-256"},internalPrivateKey,
    new TextEncoder().encode(signedNormalInternalMessage(scope,request)));
  request.internal_signature=Buffer.from(sign).toString("base64url");
  if(!await verifySignedNormalInternal(scope,request,Date.now()))throw Error("SIGNED_CONTROLLER_ROLE_HOLD");
  const ctl=new AbortController();
  const timer=setTimeout(()=>ctl.abort(),Math.min(120000,Math.max(1,scope.plan.expires_at_ms-Date.now())));
  let j,observation={transport_class:"PRE_SEND_HOLD",http_status:null};
  try{
    j=await openNormalFreeJournal({mode:"REVIEWED_SIGNED_NORMAL_FREE_TRIAL_JOURNAL",directory,binding:b,expectedBindingSha256:pin,cloudCustody});
    if(!signedNormalFresh(scope,Date.now()))throw Error("SIGNED_CONTROLLER_PLAN_HOLD");
    await j.markRequestStarted({control:"LIVE_SIGNED_VERIFIED",binding_sha256:pin,worker_version_id:b.worker_version_id,
      worker_deployment_id:b.worker_deployment_id,plan_receipt_sha256:b.plan_receipt_sha256});
    if(ctl.signal.aborted||!signedNormalFresh(scope,Date.now()))throw Error("SIGNED_CONTROLLER_PLAN_HOLD");
    observation={transport_class:"TRANSPORT_UNCONFIRMED",http_status:null};
    let resp;
    try{resp=await fetcher(URL,{method:"POST",redirect:"error",signal:ctl.signal,headers:{"content-type":"application/json"},
      body:JSON.stringify(request)});}
    catch(error){observation.transport_detail=signedTransportDetail(error);throw Error("SIGNED_CONTROLLER_TRANSPORT_HOLD");}
    if(int(resp?.status,100,599)){
      observation={transport_class:resp.status===200?"HTTP_200_RECEIPT_UNCONFIRMED":"HTTP_NON_SUCCESS",http_status:resp.status};
      // Only the exact TLS endpoint, nonredirected authenticated signed response;
      // closed observed stage, never read/log a failure body or arbitrary header.
      const stage=resp.status===503&&resp.url===URL&&resp.redirected===false?resp.headers?.get("x-vietlaw-trial-stage"):null;
      if(TRIAL_FAILURE_STAGES.includes(stage))observation.authenticated_stage=stage;
    }
    const v=await boundedJson(resp,URL,8192,true);
    if(ctl.signal.aborted||!normalTrialActive(scope.plan,Date.now()))throw Error("SIGNED_CONTROLLER_RECEIPT_HOLD");
    const valid=validatedDraft(v,b,pin);await persistDraft(directory,b,valid.body);
    const terminal=await j.recordValidatedReceipt(valid.metadata);
    if(terminal.phase!=="RECEIPT_VALIDATED")throw Error("SIGNED_CONTROLLER_RECEIPT_HOLD");
    return Object.freeze({...terminal,...valid.metadata});
  }catch{
    if(j)try{await j.recordUncertain(observation);}catch{/* original exclusive journal remains hold */}
    throw Error("SIGNED_CONTROLLER_HOLD_NO_RETRY");
  }finally{clearTimeout(timer);ctl.abort();if(j)try{await j.close();}catch{throw Error("SIGNED_CONTROLLER_JOURNAL_CLOSE_HOLD");}}
}
