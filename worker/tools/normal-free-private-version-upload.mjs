// Exact private version-only setup. No deployment route exists here.
import {open,lstat,realpath,readFile} from "node:fs/promises";
import {join} from "node:path";
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {privateScratch,syncDirectory} from "./one-shot-caller-journal.mjs";
import {NORMAL_TRIAL_MODE,TRIAL_ACCOUNT,TRIAL_MODEL,TRIAL_WORKER} from "../src/normal-free-trial.js";
import {TRIAL_POLICY,TRIAL_MANIFEST,TRIAL_SOURCE,TRIAL_VERSION,TRIAL_PROMPT} from "../src/normal-trial-admitted.js";
const MODE="AUTHORIZED_ND466_VERSION_ONLY_V1";
const OLD="32f788cd-628a-454c-a713-adf488cca906",OLD_DEPLOY="e33f847a-8a36-4101-acf3-10a3328c1b7e";
const RELEASE="2d381b7d886f772a28b80e92eec65293ab98993ab1030fca6a495c612460611e";
const H=v=>createHash("sha256").update(v).digest("hex");
const exact=(o,k)=>o!==null&&typeof o==="object"&&!Array.isArray(o)&&Object.keys(o).length===k.length&&k.every(x=>Object.hasOwn(o,x));
const ID=/^[0-9a-f]{32}$/,UUID=/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/,SHA=/^[0-9a-f]{64}$/;
const MODULES=["admitted.js","free-provider-hard-stop.js","free-provider-reservation-candidate.js","index.js","normal-free-trial.js","normal-trial-admitted.js","one-shot.js","quota.js","receipt-read.js"];
async function input(){
  const parts=[];let n=0;for await(const v of process.stdin){const b=Buffer.from(v);n+=b.length;if(n>16384)throw Error("INPUT");parts.push(b);}
  const bytes=Buffer.concat(parts,n);
  try{return JSON.parse(new TextDecoder("utf-8",{fatal:true}).decode(bytes));}
  finally{bytes.fill(0);for(const p of parts)p.fill(0);}
}
async function req(url,method,token,body){
  const r=await fetch(url,{method,redirect:"error",signal:AbortSignal.timeout(30000),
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
function oldActive(r){
  const d=r?.deployments?.[0];return d?.id===OLD_DEPLOY&&Array.isArray(d.versions)&&d.versions.length===1&&d.versions[0].version_id===OLD&&d.versions[0].percentage===100;
}
async function main(){
  if(process.argv.length!==3||process.argv[2]!==MODE)throw Error("OFF");
  const s=await input();
  if(!exact(s,["directory","control_sha256","editor_token","internal_bearer"])||!SHA.test(s.control_sha256??"")||
     typeof s.editor_token!=="string"||!s.editor_token||typeof s.internal_bearer!=="string"||!/^[A-Za-z0-9_-]{43,128}$/.test(s.internal_bearer))
    throw Error("CUSTODY");
  const directory=await privateScratch(s.directory),path=join(directory,"reviewed-upload-packet.json"),stat=await lstat(path);
  if(!stat.isFile()||stat.isSymbolicLink()||stat.size<2||stat.size>16384||await realpath(path)!==path)throw Error("PACKET");
  const raw=new TextDecoder("utf-8",{fatal:true}).decode(await readFile(path)),packet=JSON.parse(raw);
  if(JSON.stringify(packet)!==raw||!exact(packet,["accountId","controlRaw","controlSha256","releaseSha256"])||
    !ID.test(packet.accountId??"")||H("cf-account:"+packet.accountId)!==TRIAL_ACCOUNT||
    packet.controlSha256!==s.control_sha256||H(packet.controlRaw)!==s.control_sha256||packet.releaseSha256!==RELEASE)
    throw Error("PACKET");
  const c=JSON.parse(packet.controlRaw);
  if(JSON.stringify(c)!==packet.controlRaw||!exact(c,["schema","reviewed","account_sha256","worker","model","policy_sha256",
      "candidate_manifest_sha256","worker_release_sha256","source_sha256","prompt_sha256","document_version_sha256",
      "admin_public_jwk","admin_public_jwk_sha256"])||
    c.schema!==1||c.reviewed!==true||c.account_sha256!==TRIAL_ACCOUNT||c.worker!==TRIAL_WORKER||c.model!==TRIAL_MODEL||
    c.policy_sha256!==TRIAL_POLICY||c.candidate_manifest_sha256!==TRIAL_MANIFEST||c.worker_release_sha256!==RELEASE||
    c.source_sha256!==TRIAL_SOURCE||c.prompt_sha256!==TRIAL_PROMPT||c.document_version_sha256!==TRIAL_VERSION||
    !exact(c.admin_public_jwk,["kty","crv","x","y"])||c.admin_public_jwk.kty!=="EC"||c.admin_public_jwk.crv!=="P-256"||
    ![c.admin_public_jwk.x,c.admin_public_jwk.y].every(x=>typeof x==="string"&&/^[A-Za-z0-9_-]{43}$/.test(x))||
    H(JSON.stringify(c.admin_public_jwk))!==c.admin_public_jwk_sha256)throw Error("CONTROL");
  await crypto.subtle.importKey("jwk",c.admin_public_jwk,{name:"ECDSA",namedCurve:"P-256"},false,["verify"]);
  let manifest="";
  const modules=MODULES.map(name=>{const bytes=execFileSync("git",["show","HEAD:worker/src/"+name],{maxBuffer:512*1024});
    manifest+=name+" "+bytes.length+" "+H(bytes)+"\n";return {name,content_type:"application/javascript+module",content_base64:bytes.toString("base64")};});
  if(H(manifest)!==RELEASE)throw Error("RELEASE");
  const root="https://api.cloudflare.com/client/v4/accounts/"+packet.accountId+"/workers/";
  const deploy=root+"scripts/"+TRIAL_WORKER+"/deployments",versions=root+"workers/"+TRIAL_WORKER+"/versions";
  if(!oldActive(await req(deploy,"GET",s.editor_token)))throw Error("OLD_DEPLOYMENT");
  const old=await req(versions+"/"+OLD,"GET",s.editor_token);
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
  const handle=await open(join(directory,"version-upload-attempt.jsonl"),"wx",0o600);
  const append=async(record)=>{const line=JSON.stringify(record)+"\n";const {bytesWritten}=await handle.write(line,null,"utf8");
    if(bytesWritten!==Buffer.byteLength(line))throw Error("JOURNAL");await handle.sync();};
  try{
    await append({phase:"UPLOAD_STARTED",release_sha256:RELEASE,control_sha256:packet.controlSha256,prior_version_id:OLD,prior_deployment_id:OLD_DEPLOY});
    await syncDirectory(directory);
    const v=await req(versions,"POST",s.editor_token,{main_module:"index.js",compatibility_date:"2026-12-30",
      usage_model:"standard",modules,bindings});
    if(!UUID.test(v.id??"")||v.id===OLD)throw Error("VERSION");
    const result={phase:"VERSION_UPLOADED_NOT_DEPLOYED",version_id:v.id,release_sha256:RELEASE,
      control_sha256:packet.controlSha256,prior_version_id:OLD,prior_deployment_id:OLD_DEPLOY};
    if(!oldActive(await req(deploy,"GET",s.editor_token)))throw Error("DEPLOYMENT_CHANGED");
    await append(result);console.log(JSON.stringify(result));
  }catch{try{await append({phase:"UNCERTAIN_NO_RETRY"});}catch{}throw Error("UPLOAD_HOLD");}
  finally{await handle.close();}
}
main().catch(()=>{console.error("NORMAL_VERSION_UPLOAD_HOLD_NO_RETRY");process.exitCode=1;});
