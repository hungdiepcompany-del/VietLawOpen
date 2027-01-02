// Explicit local operator CLI. No invocation from Worker or periodic jobs.
// Requires privately provisioned owner-ACL reservation and independently reviewed
// parser binary digest. Network remains unreachable without one-time marker.
import {createHash} from "node:crypto";
import {readFileSync,lstatSync,realpathSync,openSync,writeFileSync,fsyncSync,closeSync} from "node:fs";
import {resolve,join} from "node:path";
import {fileURLToPath} from "node:url";
import {spawnSync} from "node:child_process";
import {createInterface} from "node:readline/promises";
import {openLocalGazetteVolatileJournal} from "./source-journal.mjs";
import {runLocalGazetteVolatileOnce} from "./source-acquisition-bridge.mjs";
import {createVolatileGazetteQueue} from "./gazette-rss-volatile-queue.mjs";

const sha=b=>createHash("sha256").update(b).digest("hex");
const hex=s=>typeof s==="string"&&/^[a-f0-9]{64}$/u.test(s);
const clock=()=>Math.floor(Date.now()/1000);
const PIN="bdd9a434d5eb58e42f79011ccbe7faaae0644b8c418b01accafa212ddb00b145";
const EXACT="https://congbao.chinhphu.vn/cac-van-ban-moi-ban-hanh.rss";
const repo=fileURLToPath(new URL("../../",import.meta.url));
const exactPath=p=>realpathSync(p).toLowerCase()===resolve(p).toLowerCase()&&!lstatSync(p).isSymbolicLink();
function checkMarker(expected){
  if(process.platform!=="win32"||!process.stdin.isTTY||!process.stdout.isTTY||!hex(expected)||!process.env.LOCALAPPDATA)throw Error("local_operator_required");
  const dir=join(process.env.LOCALAPPDATA,"VietLawOpen-Rss-Private");
  const marker=join(dir,"gazette-first-reservation.json");
  if(!exactPath(dir)||!exactPath(marker)||lstatSync(marker).size>4096)throw Error("marker_scope");
  const bytes=readFileSync(marker);if(sha(bytes)!==expected)throw Error("marker_digest");
  const m=JSON.parse(bytes),now=clock();
  if(!m||Object.keys(m).length!==7||m.schema!==1||m.status!=="reserved"||m.policy_sha256!==PIN||
    !hex(m.approval_sha256)||!hex(m.parser_sha256)||!Number.isSafeInteger(m.reserved_at_utc)||
    !Number.isSafeInteger(m.expires_at_utc)||m.reserved_at_utc>now||m.expires_at_utc<=now||
    m.expires_at_utc-m.reserved_at_utc>300||Math.floor(m.reserved_at_utc/86400)!==Math.floor(now/86400))throw Error("marker_scope");
  const policy=readFileSync(join(repo,"docs/source-rights/gazette-rss/policy-draft-20270102.json"));
  const parser=join(repo,"target/release/examples/gazette_rss_discovery.exe");
  if(sha(policy)!==PIN||!exactPath(parser)||sha(readFileSync(parser))!==m.parser_sha256)throw Error("policy_parser_digest");
  // An independent exclusive latch blocks replay even if the prior process
  // failed or died before reporting an outcome. No raw source is written.
  const started=join(dir,"gazette-first-started.json");
  const fd=openSync(started,"wx",0o600);
  try{writeFileSync(fd,JSON.stringify({schema:1,marker_sha256:expected,started_at_utc:now}));fsyncSync(fd);}finally{closeSync(fd);}
  return {m,policy,parser};
}
async function main(){
  const [flag,expected]=process.argv.slice(2);
  if(flag!=="--approved-local-once"||process.argv.length!==4)throw Error("disabled_by_default");
  const {m,policy,parser}=checkMarker(expected);
  const journal=await openLocalGazetteVolatileJournal(policy,m.approval_sha256,m.expires_at_utc,clock);
  const queue=createVolatileGazetteQueue(m.expires_at_utc,clock);
  let outcome,rl=null;
  try{
    const transport=({url,method,signal})=>{
      if(url!==EXACT||method!=="GET")throw Error("scope");
      return fetch(url,{method,redirect:"error",credentials:"omit",headers:{"Accept":"text/xml","Accept-Encoding":"identity"},signal});
    };
    const parse=({source,mode,exact_url,bytes,body_sha256,max_items})=>{
      const child=spawnSync(parser,[source,mode,exact_url,body_sha256,String(max_items),"1048576"],
        {input:bytes,maxBuffer:2*1048576,timeout:4000,windowsHide:true});
      if(child.error||child.status!==0)throw Error("parser_hold");
      return queue.accept(JSON.parse(child.stdout.toString("utf8")));
    };
    outcome=await runLocalGazetteVolatileOnce(journal,transport,parse,clock);
    if(outcome.status!=="PrivateReceiptCommitted"||!queue.count())throw Error("no_committed_volatile_candidates");
    const n=queue.count();
    console.log(JSON.stringify({status:"VolatileCandidatesReady",count:n,expires_at_utc:m.expires_at_utc,attribution:"congbao.chinhphu.vn"}));
    // The supervisor may inspect a SCREENED candidate in the private live
    // terminal only. No saved feed or output file, no automatic link following.
    rl=createInterface({input:process.stdin,output:process.stdout,terminal:true});
    while(queue.count()){
      const signal=AbortSignal.timeout(Math.max(1,(m.expires_at_utc-clock())*1000));
      let command;try{command=(await rl.question("Private review (number 1.."+n+" or done): ",{signal})).trim();}catch{break;}
      if(command==="done")break;
      if(!/^\d{1,2}$/u.test(command))continue;
      const item=queue.review(Number(command)-1);if(item)console.log(JSON.stringify(item));
    }
    console.log(JSON.stringify({status:"VolatileSessionDisposed",screened_count:n}));
  }finally{rl?.close();queue.close();journal.close();}
}
main().catch(()=>{console.error("HOLD_ONE_SHOT_STOP_NO_RETRY");process.exitCode=1;});
