// Exact private version-only setup. No deployment route exists here.
import {open,lstat,realpath,readFile} from "node:fs/promises";
import {join} from "node:path";
import {pathToFileURL} from "node:url";
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {privateScratch,syncDirectory} from "./one-shot-caller-journal.mjs";
import {NORMAL_TRIAL_MODE,TRIAL_ACCOUNT,TRIAL_MODEL,TRIAL_WORKER} from "../src/normal-free-trial.js";
import {TRIAL_POLICY,TRIAL_MANIFEST,TRIAL_SOURCE,TRIAL_VERSION,TRIAL_PROMPT} from "../src/normal-trial-admitted.js";
const MODE="AUTHORIZED_ND466_VERSION_ONLY_V1";
export const WINDOW2="AUTHORIZED_ND466_SINGLE_SESSION_V1";
const WINDOW2_DEPLOY="ab483e3d-2b89-4c73-a3f9-a13746347f7f";
const OLD_RELEASE="c9ca6d3f32d9580bc381909febe57590b0e682a7bb084aada2a2acdc04504fd3";
const CLOSED_CONTROL="aec6c0004bb9c9f3466100f193d52051db33c0da212f07d670bd58e245f3cc52";
const CLOSED_KEY="8666dadee56af1c15f2fb99932b4c7e8becc20849ebad9ee766e1c03aad7642a";
const CLOSED_CANDIDATE="0f029260-e43c-48e4-9f66-52e5fc639c75";
const OLD="32f788cd-628a-454c-a713-adf488cca906",OLD_DEPLOY="e33f847a-8a36-4101-acf3-10a3328c1b7e";
const RELEASE="2d381b7d886f772a28b80e92eec65293ab98993ab1030fca6a495c612460611e";
const H=v=>createHash("sha256").update(v).digest("hex");
const exact=(o,k)=>o!==null&&typeof o==="object"&&!Array.isArray(o)&&Object.keys(o).length===k.length&&k.every(x=>Object.hasOwn(o,x));
const ID=/^[0-9a-f]{32}$/,UUID=/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/,SHA=/^[0-9a-f]{64}$/;
const MODULES=["admitted.js","free-provider-hard-stop.js","free-provider-reservation-candidate.js","index.js","normal-free-trial.js","normal-trial-admitted.js","one-shot.js","quota.js","receipt-read.js"];
export async function readPrivateInput(){
  const parts=[];let n=0;for await(const v of process.stdin){const b=Buffer.from(v);n+=b.length;if(n>16384)throw Error("INPUT");parts.push(b);}
  const bytes=Buffer.concat(parts,n);
  try{return JSON.parse(new TextDecoder("utf-8",{fatal:true}).decode(bytes));}
  finally{bytes.fill(0);for(const p of parts)p.fill(0);}
}
async function req(url,method,token,body,fetcher){
  const r=await fetcher(url,{method,redirect:"error",signal:AbortSignal.timeout(30000),
    headers:{authorization:"Bearer "+token,accept:"application/json",...(body?{"content-type":"application/json"}:{})},
    ...(body?{body:JSON.stringify(body)}:{})});
  if(![200,201].includes(r.status)||r.redirected||r.url!==url||!/^application\/json(?:\s*;\s*charset=utf-8)?$/i.test(r.headers.get("content-type")??"")||!r.body)
    throw Error("PROVIDER");
  const rd=r.body.getReader();let n=0;const parts=[];
  try{
    for(;;){const {value,done}=await rd.read();if(done)break;n+=value.length;if(n>512*1024)throw Error("PROVIDER");parts.push(Buffer.from(value));}
    const v=JSON.parse(new TextDecoder("utf-8",{fatal:true}).decode(Buffer.concat(parts,n)));
    if(v?.success!==true||!v.result)throw Error("PROVIDER");return v.result;
  }finally{void rd.cancel().catch(()=>{});rd.releaseLock();}
}
function oldActive(r,priorDeployment){
  const d=r?.deployments?.[0];return d?.id===priorDeployment&&Array.isArray(d.versions)&&d.versions.length===1&&d.versions[0].version_id===OLD&&d.versions[0].percentage===100;
}
async function privateFile(directory,name,cap){
  const path=join(directory,name),stat=await lstat(path);
  if(!stat.isFile()||stat.isSymbolicLink()||stat.size<2||stat.size>cap||await realpath(path)!==path)throw Error("PRIVATE_FILE");
  return await readFile(path);
}
async function absent(path){try{await lstat(path);return false;}catch(e){if(e?.code==="ENOENT")return true;throw Error("PRIVATE_PATH");}}
export async function closedFirstWindow(directory){
  const raw=(await privateFile(directory,"version-upload-attempt.jsonl",4096)).toString("utf8");
  const records=raw.trimEnd().split("\n").map(JSON.parse);
  if(records.length!==2||records[0].phase!=="UPLOAD_STARTED"||records[1].phase!=="VERSION_UPLOADED_NOT_DEPLOYED"||
    records[1].version_id!==CLOSED_CANDIDATE||!records.every(x=>x.control_sha256===CLOSED_CONTROL&&x.release_sha256===RELEASE&&
      x.prior_version_id===OLD&&x.prior_deployment_id===OLD_DEPLOY)||
    H(await privateFile(directory,"reviewed-controller-packet.expired-2c8691e9.json",16384))!=="8825e72d8240b9eced6dd1cbeb98aa6529d646f54d754be47cd48ce32711d6dd"||
    !await absent(join(directory,TRIAL_PROMPT+".jsonl"))||!await absent(join(directory,TRIAL_PROMPT+".private-draft.json"))||
    !await absent(join(directory,"reviewed-controller-packet.json")))throw Error("FIRST_WINDOW_HOLD");
}
function manifestOf(modules){
  if(!Array.isArray(modules)||!modules.length||modules.length>32)throw Error("READ_ONLY_MODULES");
  const sorted=[...modules].sort((a,b)=>a.name.localeCompare(b.name));
  if(new Set(sorted.map(m=>m.name)).size!==sorted.length)throw Error("READ_ONLY_MODULES");
  return H(sorted.map(m=>{if(typeof m.name!=="string"||m.content_type!=="application/javascript+module"||typeof m.content_base64!=="string")throw Error("READ_ONLY_MODULES");
    const b=Buffer.from(m.content_base64,"base64");if(!b.length||b.toString("base64")!==m.content_base64)throw Error("READ_ONLY_MODULES");
    return m.name+" "+b.length+" "+H(b)+"\n";}).join(""));
}
export async function stageReviewedVersion(mode,s,fetcher=fetch){
  const second=mode===WINDOW2;
  if(!second&&mode!==MODE)throw Error("OFF");
  const keys=["directory","control_sha256","editor_token","internal_bearer",...(second?["api_token"]:[])];
  if(!exact(s,keys)||!SHA.test(s.control_sha256??"")||typeof s.editor_token!=="string"||!s.editor_token||
    typeof s.internal_bearer!=="string"||!/^[A-Za-z0-9_-]{43,128}$/.test(s.internal_bearer)||
    (second&&(typeof s.api_token!=="string"||!s.api_token||s.api_token===s.editor_token)))throw Error("CUSTODY");
  const directory=await privateScratch(s.directory),name=second?"reviewed-upload-session2-packet.json":"reviewed-upload-packet.json";
  if(second)await closedFirstWindow(directory);
  const raw=new TextDecoder("utf-8",{fatal:true}).decode(await privateFile(directory,name,16384)),packet=JSON.parse(raw);
  const common=["accountId","controlRaw","controlSha256","releaseSha256"];
  if(JSON.stringify(packet)!==raw||!exact(packet,second?[...common,"window","prior_deployment_id","prior_version_id","session_deadline_ms"]:common)||
    !ID.test(packet.accountId??"")||H("cf-account:"+packet.accountId)!==TRIAL_ACCOUNT||
    packet.controlSha256!==s.control_sha256||H(packet.controlRaw)!==s.control_sha256||packet.releaseSha256!==RELEASE)
    throw Error("PACKET");
  const priorDeployment=second?WINDOW2_DEPLOY:OLD_DEPLOY;
  if(second&&(packet.window!=="ND466_WINDOW2_OWNER_APPROVED"||packet.prior_deployment_id!==priorDeployment||
    packet.prior_version_id!==OLD||packet.controlSha256===CLOSED_CONTROL||!Number.isSafeInteger(packet.session_deadline_ms)||
    packet.session_deadline_ms<Date.now()+120000||packet.session_deadline_ms>Date.now()+900000))throw Error("WINDOW2_HOLD");
  const c=JSON.parse(packet.controlRaw);
  if(JSON.stringify(c)!==packet.controlRaw||!exact(c,["schema","reviewed","account_sha256","worker","model","policy_sha256",
      "candidate_manifest_sha256","worker_release_sha256","source_sha256","prompt_sha256","document_version_sha256",
      "admin_public_jwk","admin_public_jwk_sha256"])||
    c.schema!==1||c.reviewed!==true||c.account_sha256!==TRIAL_ACCOUNT||c.worker!==TRIAL_WORKER||c.model!==TRIAL_MODEL||
    c.policy_sha256!==TRIAL_POLICY||c.candidate_manifest_sha256!==TRIAL_MANIFEST||c.worker_release_sha256!==RELEASE||
    c.source_sha256!==TRIAL_SOURCE||c.prompt_sha256!==TRIAL_PROMPT||c.document_version_sha256!==TRIAL_VERSION||
    !exact(c.admin_public_jwk,["kty","crv","x","y"])||c.admin_public_jwk.kty!=="EC"||c.admin_public_jwk.crv!=="P-256"||
    ![c.admin_public_jwk.x,c.admin_public_jwk.y].every(x=>typeof x==="string"&&/^[A-Za-z0-9_-]{43}$/.test(x))||
    H(JSON.stringify(c.admin_public_jwk))!==c.admin_public_jwk_sha256||(second&&c.admin_public_jwk_sha256===CLOSED_KEY))throw Error("CONTROL");
  await crypto.subtle.importKey("jwk",c.admin_public_jwk,{name:"ECDSA",namedCurve:"P-256"},false,["verify"]);
  let manifest="";
  const modules=MODULES.map(name=>{const bytes=execFileSync("git",["show","HEAD:worker/src/"+name],{maxBuffer:512*1024});
    manifest+=name+" "+bytes.length+" "+H(bytes)+"\n";return {name,content_type:"application/javascript+module",content_base64:bytes.toString("base64")};});
  if(H(manifest)!==RELEASE)throw Error("RELEASE");
  const root="https://api.cloudflare.com/client/v4/accounts/"+packet.accountId+"/workers/";
  const deploy=root+"scripts/"+TRIAL_WORKER+"/deployments",versions=root+"workers/"+TRIAL_WORKER+"/versions";
  const request=(url,method,token,body)=>req(url,method,token,body,fetcher);
  if(!oldActive(await request(deploy,"GET",s.editor_token),priorDeployment))throw Error("OLD_DEPLOYMENT");
  const old=await request(versions+"/"+OLD,"GET",s.editor_token);
  if(second){
    // Prove the separately entered read-only credential works before upload.
    if(!oldActive(await request(deploy,"GET",s.api_token),priorDeployment))throw Error("READ_ONLY_DEPLOYMENT");
    const ro=await request(versions+"/"+OLD+"?include=modules","GET",s.api_token);
    if(ro.id!==OLD||ro.migration_tag!=="v1"||manifestOf(ro.modules)!==OLD_RELEASE)throw Error("READ_ONLY_VERSION");
  }
  const set=new Map((old.bindings??[]).map(b=>[b.name,b]));
  if(old.id!==OLD||old.usage_model!=="standard"||old.compatibility_date!=="2026-12-30"||old.migration_tag!=="v1"||
     set.size!==6||set.get("AI")?.type!=="ai"||set.get("QUOTA")?.type!=="durable_object_namespace"||
     set.get("QUOTA")?.class_name!=="Quota"||H("cf-do-namespace:"+set.get("QUOTA")?.namespace_id)!=="11259857f451406490e5561fd50e1662ea170dcfce5a73cc2cd407ea0853cbed"||
     set.get("ADMIN_BEARER_SECRET")?.type!=="secret_text"||set.get("INTERNAL_BEARER_SECRET")?.type!=="secret_text"||
     set.get("ENABLE_INFERENCE")?.text!=="false"||set.get("ACCOUNT_PLAN_VERIFIED")?.text!=="UNVERIFIED")
    throw Error("OLD_VERSION");
  const inherit=name=>({name,type:"inherit",version_id:OLD});
  const text=(name,value)=>({name,type:"plain_text",text:value});
  const bindings=[inherit("AI"),inherit("QUOTA"),inherit("ADMIN_BEARER_SECRET"),
    {name:"INTERNAL_BEARER_SECRET",type:"secret_text",text:s.internal_bearer},
    text("ENABLE_INFERENCE","false"),text("ACCOUNT_PLAN_VERIFIED","UNVERIFIED"),
    text("NORMAL_FREE_TRIAL_MODE",NORMAL_TRIAL_MODE),text("NORMAL_FREE_TRIAL_CONTROL_JSON",packet.controlRaw),
    text("NORMAL_FREE_TRIAL_CONTROL_SHA256",packet.controlSha256),{name:"CF_VERSION_METADATA",type:"version_metadata"}];
  // Exclusive persistent marker before provider write; no retry if response is
  // uncertain. No secret or module content enters marker or output.
  if(second&&Date.now()+30000>=packet.session_deadline_ms)throw Error("SESSION_UPLOAD_EXPIRED");
  const handle=await open(join(directory,second?"version-upload-attempt-window2.jsonl":"version-upload-attempt.jsonl"),"wx",0o600);
  const append=async(record)=>{const line=JSON.stringify(record)+"\n";const {bytesWritten}=await handle.write(line,null,"utf8");
    if(bytesWritten!==Buffer.byteLength(line))throw Error("JOURNAL");await handle.sync();};
  try{
    await append({phase:"UPLOAD_STARTED",release_sha256:RELEASE,control_sha256:packet.controlSha256,prior_version_id:OLD,prior_deployment_id:priorDeployment});
    await syncDirectory(directory);
    if(second&&Date.now()>=packet.session_deadline_ms)throw Error("SESSION_UPLOAD_EXPIRED");
    const v=await request(versions,"POST",s.editor_token,{main_module:"index.js",compatibility_date:"2026-12-30",
      usage_model:"standard",modules,bindings});
    if(!UUID.test(v.id??"")||v.id===OLD||(second&&v.id===CLOSED_CANDIDATE))throw Error("VERSION");
    const result={phase:"VERSION_UPLOADED_NOT_DEPLOYED",version_id:v.id,release_sha256:RELEASE,
      control_sha256:packet.controlSha256,prior_version_id:OLD,prior_deployment_id:priorDeployment};
    if(!oldActive(await request(deploy,"GET",s.editor_token),priorDeployment))throw Error("DEPLOYMENT_CHANGED");
    await append(result);return Object.freeze({result,controlRaw:packet.controlRaw,deadline:packet.session_deadline_ms});
  }catch{try{await append({phase:"UNCERTAIN_NO_RETRY"});}catch{}throw Error("UPLOAD_HOLD");}
  finally{await handle.close();}
}
if(process.argv[1]&&pathToFileURL(process.argv[1]).href===import.meta.url){
  (async()=>{if(process.argv.length!==3||process.argv[2]!==MODE)throw Error("OFF");
    const stage=await stageReviewedVersion(MODE,await readPrivateInput());console.log(JSON.stringify(stage.result));
  })().catch(()=>{console.error("NORMAL_VERSION_UPLOAD_HOLD_NO_RETRY");process.exitCode=1;});
}
