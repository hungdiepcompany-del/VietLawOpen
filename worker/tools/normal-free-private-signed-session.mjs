// No credential entry: one explicit reviewed INTERNAL signer process.
// Private key is generated nonexportable, retained in process memory only,
// and used by the connected journaled caller exactly once. Root owns actual
// native connector readback/deployment/rollback; independent ADMIN signs.
import {open,lstat,realpath,readFile} from "node:fs/promises";
import {join,dirname,basename} from "node:path";
import {pathToFileURL} from "node:url";
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {privateScratch,syncDirectory} from "./one-shot-caller-journal.mjs";
// Historical ND466 journal is read-only proof; never reopen or reuse it.
import {dispatchReviewedSignedNormalTrial} from "./normal-free-trial-controller.mjs";
import {normalJournalBindingSha256} from "./normal-free-caller-journal.mjs";
import {TRIAL_ACCOUNT,TRIAL_MODEL,TRIAL_WORKER} from "../src/normal-free-trial.js";
import {TRIAL_POLICY,TRIAL_MANIFEST,TRIAL_SOURCE,TRIAL_VERSION,TRIAL_PROMPT} from "../src/normal-trial-admitted.js";
const MODE="AUTHORIZED_NQ54_SIGNED_INTERNAL_SESSION_V1";
const OLD="32f788cd-628a-454c-a713-adf488cca906",ROLLBACK="16ea203b-5194-45e5-85da-7928c1e405d7";
const HELD_ND466="6a5028e7debc5c2757262cfc98ecf83fb9792a1682b9437c03de20c48b0daf84";
const H=v=>createHash("sha256").update(v).digest("hex");
const SHA=/^[0-9a-f]{64}$/;
const exact=(o,k)=>o!==null&&typeof o==="object"&&!Array.isArray(o)&&Object.keys(o).length===k.length&&k.every(x=>Object.hasOwn(o,x));
const MODULES=["admitted.js","free-provider-hard-stop.js","free-provider-reservation-candidate.js","index.js","normal-free-trial.js","normal-trial-admitted.js","one-shot.js","quota.js","receipt-read.js"];
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function readPrivate(path,cap=16384,missing=false){
  let s;try{s=await lstat(path);}catch(e){if(missing&&e?.code==="ENOENT")return null;throw Error("PACKET");}
  if(!s.isFile()||s.isSymbolicLink()||s.size<2||s.size>cap||await realpath(path)!==path)throw Error("PACKET");
  return readFile(path);
}
async function absent(path){try{await lstat(path);return false;}catch(e){if(e?.code==="ENOENT")return true;throw Error("PATH");}}
async function marker(dir,name,value){
  const f=await open(join(dir,name),"wx",0o600);
  try{const raw=JSON.stringify(value)+"\n";const {bytesWritten}=await f.write(raw,null,"utf8");if(bytesWritten!==Buffer.byteLength(raw))throw Error("MARKER");await f.sync();}
  finally{await f.close();}
  await syncDirectory(dir);
}
function moduleManifest(){
  return H(MODULES.map(name=>{const b=execFileSync("git",["show","HEAD:worker/src/"+name],{maxBuffer:512*1024});
    return name+" "+b.length+" "+H(b)+"\n";}).join(""));
}
async function main(){
  if(process.argv.length!==5||process.argv[2]!==MODE||!SHA.test(process.argv[4]??""))throw Error("OFF");
  const directory=await privateScratch(process.argv[3]),expectedAuthoritySha256=process.argv[4];
  if(basename(directory)!=="vietlawopen-nq54-controlled-one-shot")throw Error("NQ54_DIRECTORY");
  const historical=await privateScratch(join(dirname(directory),"vietlawopen-nd466-controlled-one-shot"));
  const previous=(await readPrivate(join(historical,HELD_ND466+".jsonl"))).toString("utf8").trim().split("\n").map(JSON.parse);
  const terminal=JSON.parse((await readPrivate(join(historical,"signed-internal-session-terminal.json"))).toString("utf8"));
  if(previous.length!==3||previous.map(r=>r.phase).join(",")!=="READY,REQUEST_STARTED,UNCERTAIN"||
     !previous.every(r=>r.attempt_id===HELD_ND466)||terminal.phase!=="HOLD_NO_RETRY"||
     !await absent(join(historical,HELD_ND466+".private-draft.json")))throw Error("PREVIOUS_ND466_HOLD");
  for(const n of ["signed-version-upload-attempt.jsonl","signed-internal-session-ready.json","signed-internal-session-terminal.json",
    "reviewed-signed-controller-packet.json","reviewed-signed-controller-packet.pending.json",TRIAL_PROMPT+".jsonl",TRIAL_PROMPT+".private-draft.json"])
    if(!await absent(join(directory,n)))throw Error("PREVIOUS_ATTEMPT");
  const raw=new TextDecoder("utf-8",{fatal:true}).decode(await readPrivate(join(directory,"reviewed-signed-session-authority.json")));
  const a=JSON.parse(raw),now=Date.now();
  if(JSON.stringify(a)!==raw||H(raw)!==expectedAuthoritySha256||!exact(a,["schema","account_sha256","worker","model",
    "prior_deployment_id","prior_version_id","policy_sha256","candidate_manifest_sha256","document_version_sha256",
    "source_sha256","prompt_sha256","worker_release_sha256","session_deadline_ms"])||
    a.schema!=="NQ54_SIGNED_OWNER_APPROVED_V1"||a.account_sha256!==TRIAL_ACCOUNT||a.worker!==TRIAL_WORKER||a.model!==TRIAL_MODEL||
    a.prior_deployment_id!==ROLLBACK||a.prior_version_id!==OLD||a.policy_sha256!==TRIAL_POLICY||
    a.candidate_manifest_sha256!==TRIAL_MANIFEST||a.document_version_sha256!==TRIAL_VERSION||
    a.source_sha256!==TRIAL_SOURCE||a.prompt_sha256!==TRIAL_PROMPT||a.worker_release_sha256!==moduleManifest()||
    !Number.isSafeInteger(a.session_deadline_ms)||a.session_deadline_ms<now+120000||a.session_deadline_ms>now+1200000)
    throw Error("AUTHORITY");
  // This private key never leaves the process. Public key is exportable; key
  // material must match the separately reviewed version control before use.
  const key=await crypto.subtle.generateKey({name:"ECDSA",namedCurve:"P-256"},false,["sign","verify"]);
  if(key.privateKey.extractable!==false)throw Error("KEY");
  const j=await crypto.subtle.exportKey("jwk",key.publicKey),publicJwk={kty:j.kty,crv:j.crv,x:j.x,y:j.y};
  const publicPin=H(JSON.stringify(publicJwk));
  const ready={phase:"INTERNAL_KEY_READY_NO_DISPATCH",pid:process.pid,authority_sha256:expectedAuthoritySha256,
    public_jwk:publicJwk,public_jwk_sha256:publicPin,worker_release_sha256:a.worker_release_sha256,session_deadline_ms:a.session_deadline_ms};
  await marker(directory,"signed-internal-session-ready.json",ready);
  console.log(JSON.stringify(ready));
  try{
    for(;;){
      const now=Date.now();if(now>=a.session_deadline_ms)throw Error("SESSION_EXPIRED");
      const bytes=await readPrivate(join(directory,"reviewed-signed-controller-packet.json"),16384,true);
      if(!bytes){await delay(Math.min(500,Math.max(1,a.session_deadline_ms-Date.now())));continue;}
      const text=new TextDecoder("utf-8",{fatal:true}).decode(bytes),p=JSON.parse(text);
      if(JSON.stringify(p)!==text||!exact(p,["binding","expectedBindingSha256","approvedPolicySha256","controlRaw",
        "expectedControlSha256","planReceiptRaw","planReceiptSignature","connectorReadbackRaw"]))throw Error("PACKET");
      const c=JSON.parse(p.controlRaw),b=p.binding;
      if(H(p.controlRaw)!==p.expectedControlSha256||c.internal_public_jwk_sha256!==publicPin||
        JSON.stringify(c.internal_public_jwk)!==JSON.stringify(publicJwk)||c.worker_release_sha256!==a.worker_release_sha256||
        p.approvedPolicySha256!==a.policy_sha256||b.worker_release_sha256!==a.worker_release_sha256||b.worker_version_id===OLD||
        b.worker_deployment_id===ROLLBACK||normalJournalBindingSha256(b)!==p.expectedBindingSha256||
        b.expires_at_ms>a.session_deadline_ms||b.expires_at_ms<=Date.now())throw Error("SESSION_BINDING");
      const result=await dispatchReviewedSignedNormalTrial({mode:"AUTHORIZED_NQ54_SIGNED_NORMAL_TRIAL_V1",directory,
        binding:b,expectedBindingSha256:p.expectedBindingSha256,approvedPolicySha256:p.approvedPolicySha256,
        controlRaw:p.controlRaw,expectedControlSha256:p.expectedControlSha256,planReceiptRaw:p.planReceiptRaw,
        planReceiptSignature:p.planReceiptSignature,connectorReadbackRaw:p.connectorReadbackRaw,internalPrivateKey:key.privateKey});
      await marker(directory,"signed-internal-session-terminal.json",{phase:result.phase,version_id:b.worker_version_id,
        authority_sha256:expectedAuthoritySha256,observed_at_ms:Date.now()});console.log(JSON.stringify(result));return;
    }
  }catch{
    try{await marker(directory,"signed-internal-session-terminal.json",{phase:"HOLD_NO_RETRY",authority_sha256:expectedAuthoritySha256,
      observed_at_ms:Date.now()});}catch{/* original journal/ready marker remains */}
    throw Error("SIGNED_SESSION_HOLD");
  }
}
if(process.argv[1]&&pathToFileURL(process.argv[1]).href===import.meta.url)
  main().catch(()=>{console.error("NORMAL_SIGNED_SESSION_HOLD_NO_RETRY");process.exitCode=1;});
