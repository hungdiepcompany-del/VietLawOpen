// Explicit local operator CLI. No invocation from Worker or periodic jobs.
// Requires privately provisioned owner-ACL reservation and independently reviewed
// parser and runtime digests. Network is unreachable without one-time marker.
import {createHash} from "node:crypto";
import {readFileSync,lstatSync,realpathSync,openSync,readSync,writeFileSync,fsyncSync,closeSync} from "node:fs";
import {resolve,join} from "node:path";
import {fileURLToPath} from "node:url";
import {spawnSync} from "node:child_process";
import {createInterface} from "node:readline/promises";
import {openLocalGazetteVolatileJournal} from "./source-journal.mjs";
import {runLocalGazetteVolatileOnce} from "./source-acquisition-bridge.mjs";
import {createVolatileGazetteQueue} from "./gazette-rss-volatile-queue.mjs";
import {localTerminalRecord} from "./gazette-rss-local-result.mjs";

const sha=b=>createHash("sha256").update(b).digest("hex");
const hex=s=>typeof s==="string"&&/^[a-f0-9]{64}$/u.test(s);
const clock=()=>Math.floor(Date.now()/1000);
const PIN="bdd9a434d5eb58e42f79011ccbe7faaae0644b8c418b01accafa212ddb00b145";
const EXACT="https://congbao.chinhphu.vn/cac-van-ban-moi-ban-hanh.rss";
const repo=fileURLToPath(new URL("../../",import.meta.url));
const exactPath=p=>realpathSync(p).toLowerCase()===resolve(p).toLowerCase()&&!lstatSync(p).isSymbolicLink();
function digestFile(path){
  const fd=openSync(path,"r"), hash=createHash("sha256"),chunk=Buffer.alloc(65536);
  try{for(;;){const n=readSync(fd,chunk,0,chunk.length,null);if(!n)break;hash.update(chunk.subarray(0,n));}return hash.digest("hex");}
  finally{closeSync(fd);}
}
function writeExclusive(path,record){
  const fd=openSync(path,"wx",0o600);
  try{writeFileSync(fd,JSON.stringify(record));fsyncSync(fd);}finally{closeSync(fd);}
}
function checkMarker(expected){
  if(process.platform!=="win32"||!process.stdin.isTTY||!process.stdout.isTTY||!hex(expected)||!process.env.LOCALAPPDATA)throw Error("local_operator_required");
  const dir=join(process.env.LOCALAPPDATA,"VietLawOpen-Rss-Private");
  const marker=join(dir,"gazette-first-reservation.json");
  if(!exactPath(dir)||!exactPath(marker)||lstatSync(marker).size>4096)throw Error("marker_scope");
  const bytes=readFileSync(marker);if(sha(bytes)!==expected)throw Error("marker_digest");
  const m=JSON.parse(bytes);
  const fields=["schema","status","policy_sha256","approval_sha256","parser_sha256","node_sha256","node_version","reserved_at_utc","expires_at_utc"];
  const now=clock();
  if(!m||Object.keys(m).length!==fields.length||fields.some(k=>!Object.hasOwn(m,k))||m.schema!==1||m.status!=="reserved"||m.policy_sha256!==PIN||
    !hex(m.approval_sha256)||!hex(m.parser_sha256)||!hex(m.node_sha256)||!/^v(?:24|2[5-9]|[3-9]\d)\.\d+\.\d+$/.test(m.node_version)||
    process.version!==m.node_version||!exactPath(process.execPath)||digestFile(process.execPath)!==m.node_sha256||!Number.isSafeInteger(m.reserved_at_utc)||
    !Number.isSafeInteger(m.expires_at_utc)||m.reserved_at_utc>now||m.expires_at_utc<=now||
    m.expires_at_utc-m.reserved_at_utc>300||Math.floor(m.reserved_at_utc/86400)!==Math.floor(now/86400))throw Error("marker_scope");
  const policy=readFileSync(join(repo,"docs/source-rights/gazette-rss/policy-draft-20270102.json"));
  const parser=join(repo,"target/release/examples/gazette_rss_discovery.exe");
  if(sha(policy)!==PIN||!exactPath(parser)||digestFile(parser)!==m.parser_sha256)throw Error("policy_parser_digest");
  // Independent exclusive latch remains consumed even on crash; no raw source.
  const startedAt=clock();
  if(startedAt>=m.expires_at_utc||Math.floor(startedAt/86400)!==Math.floor(now/86400))throw Error("marker_expired");
  writeExclusive(join(dir,"gazette-first-started.json"),{schema:1,marker_sha256:expected,started_at_utc:startedAt});
  return {m,policy,parser,dir};
}
async function main(){
  const [flag,expected]=process.argv.slice(2);
  if(flag!=="--approved-local-once"||process.argv.length!==4)throw Error("disabled_by_default");
  const {m,policy,parser,dir}=checkMarker(expected);
  let journal=null,queue=null,rl=null,phase="journal",reason="journal_hold",parserReason=null,disposed=false;
  try{
    journal=await openLocalGazetteVolatileJournal(policy,m.approval_sha256,m.expires_at_utc,clock);
    queue=createVolatileGazetteQueue(m.expires_at_utc,clock);
    const controller={...journal,
      reserve(raw){phase="reservation";return journal.reserve(raw);},
      commitGeneratedReceipt(raw,cause){if(cause==="metadata_only"||cause==="not_modified")phase="receipt";return journal.commitGeneratedReceipt(raw);}
    };
    const transport=async({url,method,signal})=>{
      phase="transport";
      if(url!==EXACT||method!=="GET")throw Error("scope");
      const response=await fetch(url,{method,redirect:"error",credentials:"omit",headers:{"Accept":"text/xml","Accept-Encoding":"identity"},signal});
      phase="response";return response;
    };
    const parse=({source,mode,exact_url,bytes,body_sha256,max_items})=>{
      phase="parser";
      const child=spawnSync(parser,[source,mode,exact_url,body_sha256,String(max_items),"1048576"],
        {input:bytes,maxBuffer:2*1048576,timeout:4000,windowsHide:true});
      if(child.error||child.status!==0){parserReason="parser_hold";throw Error("parser_hold");}
      let parsed;
      try{parsed=JSON.parse(child.stdout.toString("utf8"));}
      catch{parserReason="parser_hold";throw Error("parser_hold");}
      phase="screen";
      try{return queue.accept(parsed);}
      catch(e){parserReason=e?.message==="no_eligible_candidate"?"no_eligible_candidate":null;throw Error("screen_hold");}
    };
    reason="unknown_local_hold";
    const outcome=await runLocalGazetteVolatileOnce(controller,transport,parse,clock);
    if(outcome.status!=="PrivateReceiptCommitted"||!queue.count()){
      reason=outcome.status==="HOLD"?outcome.reason:"no_committed_volatile_candidates";
      return;
    }
    const n=queue.count();
    console.log(JSON.stringify({status:"VolatileCandidatesReady",count:n,expires_at_utc:m.expires_at_utc,attribution:"congbao.chinhphu.vn"}));
    phase="review";
    rl=createInterface({input:process.stdin,output:process.stdout,terminal:true});
    while(queue.count()){
      const signal=AbortSignal.timeout(Math.max(1,(m.expires_at_utc-clock())*1000));
      let command;try{command=(await rl.question("Private review (number 1.."+n+" or done): ",{signal})).trim();}catch{break;}
      if(command==="done")break;
      if(!/^\d{1,2}$/u.test(command))continue;
      const item=queue.review(Number(command)-1);if(item)console.log(JSON.stringify(item));
    }
    reason="metadata_only";
  }catch{
    // No exception text crosses this boundary. Preserve only a finite cause.
  }finally{
    try{rl?.close();}catch{reason="disposal_uncertain";}
    try{queue?.close();}catch{reason="disposal_uncertain";}
    try{journal?.close();}catch{reason="disposal_uncertain";}
    disposed=reason!=="disposal_uncertain";
    const record=localTerminalRecord({markerSha:expected,phase,reason,parserReason,finishedAt:clock(),disposed});
    // Future attempts only: exclusive terminal marker never overwrites a prior
    // result. Failure to write is HOLD; STARTED already prevents replay.
    writeExclusive(join(dir,"gazette-first-result.json"),record);
    console.log(JSON.stringify(record));
    process.exitCode=record.status==="DISPOSED"?0:1;
  }
}
main().catch(()=>{console.error("HOLD_ONE_SHOT_STOP_NO_RETRY");process.exitCode=1;});
