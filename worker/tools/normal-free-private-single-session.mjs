// One owner-private session, second window only. No deployment endpoint here.
// Root owns promotion and rollback; this process never signs plan authority.
import {lstat,realpath,readFile,open} from "node:fs/promises";
import {join} from "node:path";
import {pathToFileURL} from "node:url";
import {createHash} from "node:crypto";
import {WINDOW2,readPrivateInput,stageReviewedVersion} from "./normal-free-private-version-upload.mjs";
import {dispatchReviewedNormalTrial} from "./normal-free-trial-controller.mjs";
import {normalJournalBindingSha256} from "./normal-free-caller-journal.mjs";
import {privateScratch,syncDirectory} from "./one-shot-caller-journal.mjs";
const exact=(o,k)=>o!==null&&typeof o==="object"&&!Array.isArray(o)&&Object.keys(o).length===k.length&&k.every(x=>Object.hasOwn(o,x));
const H=v=>createHash("sha256").update(v).digest("hex");
const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
async function nextPacket(path){
  let s;try{s=await lstat(path);}catch(e){if(e?.code==="ENOENT")return null;throw Error("PACKET");}
  if(!s.isFile()||s.isSymbolicLink()||s.size<2||s.size>16384||await realpath(path)!==path)throw Error("PACKET");
  const raw=new TextDecoder("utf-8",{fatal:true}).decode(await readFile(path)),p=JSON.parse(raw);
  if(JSON.stringify(p)!==raw||!exact(p,["accountId","binding","expectedBindingSha256","approvedPolicySha256",
    "controlRaw","planReceiptRaw","planReceiptSignature"]))throw Error("PACKET");
  return p;
}
async function writeMarker(directory,name,record){
  const h=await open(join(directory,name),"wx",0o600);
  try{const raw=JSON.stringify(record)+"\n";const {bytesWritten}=await h.write(raw,null,"utf8");if(bytesWritten!==Buffer.byteLength(raw))throw Error("MARKER");await h.sync();}
  finally{await h.close();}
  await syncDirectory(directory);
}
export async function runPrivateSingleSession(s,fetcher=fetch){
  // Stage validates actual closed first window, new public key/control, exact
  // prior rollback deployment, two distinct credentials and immutable bytes.
  const directory=await privateScratch(s?.directory);
  const staged=await stageReviewedVersion(WINDOW2,s,fetcher);
  const ready={...staged.result,session_phase:"WAITING_INDEPENDENT_ADMIN",session_deadline_ms:staged.deadline,
    pid:process.pid,observed_at_ms:Date.now()};
  await writeMarker(directory,"single-session-window2-ready.json",ready);
  console.log(JSON.stringify(ready));
  // Root observes this terminal upload + living process BEFORE promotion, and
  // only publishes a complete canonical packet atomically inside private ACL
  // after independent ADMIN verifies actual serving deployment and Free plan.
  // No credential leaves this process; no second user prompt or secret file.
  const path=join(directory,"reviewed-controller-packet.json");
  try{for(;;){
    const now=Date.now();
    if(now>=staged.deadline)throw Error("SESSION_EXPIRED");
    const p=await nextPacket(path);
    if(p){
      const b=p.binding,plan=JSON.parse(p.planReceiptRaw);
      if(p.controlRaw!==staged.controlRaw||H(p.controlRaw)!==staged.result.control_sha256||
         b?.worker_version_id!==staged.result.version_id||b.worker_release_sha256!==staged.result.release_sha256||
         normalJournalBindingSha256(b)!==p.expectedBindingSha256||
         plan.worker_version_id!==staged.result.version_id||plan.worker_deployment_id!==b.worker_deployment_id||
         plan.expires_at_ms!==b.expires_at_ms||plan.expires_at_ms>staged.deadline||
         !Number.isSafeInteger(plan.expires_at_ms)||plan.expires_at_ms-Date.now()<1000)
        throw Error("SESSION_BINDING");
      // This existing adapter verifies actual serving modules and separately
      // signed plan again, fsyncs exclusive attempt and issues at most one POST.
      const result=await dispatchReviewedNormalTrial({mode:"AUTHORIZED_ND466_NORMAL_TRIAL_V1",directory,
        binding:b,expectedBindingSha256:p.expectedBindingSha256,approvedPolicySha256:p.approvedPolicySha256,
        accountId:p.accountId,scopedApiToken:s.api_token,internalSecret:s.internal_bearer,controlRaw:p.controlRaw,
        planReceiptRaw:p.planReceiptRaw,planReceiptSignature:p.planReceiptSignature,fetcher});
      await writeMarker(directory,"single-session-window2-terminal.json",{phase:result.phase,version_id:staged.result.version_id,
        control_sha256:staged.result.control_sha256,observed_at_ms:Date.now()});
      return result;
    }
    await delay(Math.min(750,Math.max(1,staged.deadline-Date.now())));
  }}catch{
    try{await writeMarker(directory,"single-session-window2-terminal.json",{phase:"HOLD_NO_RETRY",version_id:staged.result.version_id,
      control_sha256:staged.result.control_sha256,observed_at_ms:Date.now()});}catch{/* original journal/ready marker remains */}
    throw Error("SESSION_HOLD_NO_RETRY");
  }
}
if(process.argv[1]&&pathToFileURL(process.argv[1]).href===import.meta.url){
  (async()=>{if(process.argv.length!==3||process.argv[2]!==WINDOW2)throw Error("OFF");
    const result=await runPrivateSingleSession(await readPrivateInput());
    console.log(JSON.stringify(result));
  })().catch(()=>{console.error("NORMAL_SINGLE_SESSION_HOLD_NO_RETRY");process.exitCode=1;});
}
