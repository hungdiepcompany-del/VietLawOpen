// Final offline orchestration seam. No configured transport, credentials,
// scheduler, provider/client or Worker binding. No runtime injection export.
import {createHash} from "node:crypto";
import {pathToFileURL} from "node:url";
const sha=b=>createHash("sha256").update(b).digest("hex");
const hex=s=>typeof s==="string"&&/^[0-9a-f]{64}$/.test(s);
const integer=n=>Number.isSafeInteger(n)&&n>=0;
const hold=reason=>({status:"HOLD",reason});
const sources=new Set(["government","khanh_hoa","hue","gazette_rss"]);
const supported=new Set(["application/json","text/html","application/rss+xml","application/xml","text/xml"]);
export function acquireDisabled(){return hold("no_authorized_acquisition_runtime");}

function failure(outcome,reason){return {outcome,reason,body_bytes:0,body_sha256:null,items:[]};}
function boundPlan(p,now){
  return p&&p.schema===1&&sources.has(p.source)&&p.method==="GET"&&typeof p.exact_url==="string"&&
    p.exact_url.startsWith("https://")&&p.exact_url.length<=2048&&hex(p.request_id)&&hex(p.approval_sha256)&&
    integer(p.planned_at_utc)&&integer(p.valid_before_utc)&&p.planned_at_utc<=now&&now<p.valid_before_utc&&
    integer(p.max_response_bytes)&&p.max_response_bytes>=1&&p.max_response_bytes<=1048576&&
    integer(p.max_items)&&p.max_items>=1&&p.max_items<=(p.source==="gazette_rss"?50:1)&&
    p.mode===(p.source==="gazette_rss"?"rss_metadata":"exact_metadata");
}
function safeHeader(v){return typeof v==="string"&&v.length>0&&v.length<=256&&/^[ -~]+$/.test(v);}
function conditions(policy,checkpoint,source){
  const headers={};
  if(!policy.conditional_allowed)return headers;
  const c=checkpoint.conditional;
  // Controller verified this prior committed cursor and source, not a request
  // caller-supplied conditional or HTTP header.
  if(!c||c.source!==source||!hex(c.cursor_sha256)||c.cursor_sha256!==checkpoint.cursor_sha256)return headers;
  if(safeHeader(c.etag))headers["If-None-Match"]=c.etag;
  if(safeHeader(c.last_modified)&&Number.isFinite(Date.parse(c.last_modified)))headers["If-Modified-Since"]=c.last_modified;
  return headers;
}
async function readBounded(res,limit,signal){
  const rawLen=res.headers.get("content-length");
  if(rawLen!==null&&(!/^\d+$/.test(rawLen)||Number(rawLen)>limit))throw Error("size");
  if(!res.body?.getReader)throw Error("body");
  const reader=res.body.getReader(),chunks=[];let total=0;
  try{
    for(;;){
      if(signal.aborted)throw Error("timeout");
      const {done,value}=await reader.read();if(done)break;
      if(!(value instanceof Uint8Array)||value.byteLength>limit-total)throw Error("size");
      total+=value.byteLength;chunks.push(value);
    }
    if(!total)throw Error("body");
    return Buffer.concat(chunks,total);
  }catch(e){void reader.cancel().catch(()=>{});throw e;}
  finally{reader.releaseLock();}
}
async function perform(p,policy,checkpoint,transport,parseMetadata,signal){
  const headers=conditions(policy,checkpoint,p.source);
  const res=await transport({url:p.exact_url,method:"GET",redirect:"error",headers:Object.freeze(headers),signal});
  if(signal.aborted)return failure("uncertain","timeout");
  if(!res||res.redirected!==false||res.url!==p.exact_url||!integer(res.status)||typeof res.headers?.get!=="function"){
    return failure("stop","redirect_or_unexpected_response");
  }
  if(res.status===401||res.status===403)return failure("auth","authorization");
  if(res.status===429)return failure("rate","rate");
  if(res.status===304){
    if(!Object.keys(headers).length)return failure("stop","unapproved_304");
    // No parsing/download on 304; require no response body.
    const length=res.headers.get("content-length");
    if((length!==null&&length!=="0")||res.body!==null)return failure("stop","unexpected_304_body");
    return {outcome:"not_modified",reason:"not_modified",body_bytes:0,body_sha256:sha(""),items:[],next_cursor_sha256:checkpoint.cursor_sha256};
  }
  if(res.status!==200)return failure("stop","unexpected_status");
  const contentType=res.headers.get("content-type");
  const [type,...params]=typeof contentType==="string"?contentType.split(";").map(s=>s.trim().toLowerCase()):[];
  if(type!==policy.content_type||!supported.has(type)||params.some(x=>!/^charset\s*=\s*"?utf-8"?$/.test(x))){
    return failure("stop","content_type");
  }
  const encoding=res.headers.get("content-encoding");
  if(encoding!==null&&encoding.toLowerCase()!=="identity")return failure("stop","unexpected_content_encoding");
  let bytes,text;
  try{
    bytes=await readBounded(res,p.max_response_bytes,signal);
    text=new TextDecoder("utf-8",{fatal:true}).decode(bytes);
  }catch(e){return failure(signal.aborted?"uncertain":"stop",signal.aborted?"timeout":e.message==="size"?"body_size":"body_invalid");}
  if((type.includes("xml")||type.includes("rss"))&&/<!\s*(?:doctype|entity)\b/i.test(text))return failure("stop","xml_external_entity");
  let parsed;
  try{
    // A future authorized, bounded, source-specific parser must prove
    // metadata-only receipts from these exact bytes. No built-in scraper.
    parsed=await parseMetadata({source:p.source,mode:p.mode,exact_url:p.exact_url,bytes,body_sha256:sha(bytes),max_items:p.max_items,signal});
  }catch{return failure("stop","parser_error");}
  if(signal.aborted)return failure("uncertain","timeout");
  if(!parsed||!Array.isArray(parsed.metadata_json)||parsed.metadata_json.length>p.max_items||
     !(parsed.next_cursor_sha256===null||hex(parsed.next_cursor_sha256)))return failure("stop","metadata_shape");
  const items=[],seen=new Set();let total=0;
  for(const metadata_json of parsed.metadata_json){
    if(typeof metadata_json!=="string"||!metadata_json.length)return failure("stop","metadata_shape");
    total+=Buffer.byteLength(metadata_json);
    if(total>Math.min(262144,p.max_response_bytes))return failure("stop","metadata_size");
    try{const v=JSON.parse(metadata_json);if(!v||typeof v!=="object"||Array.isArray(v))return failure("stop","metadata_shape");}
    catch{return failure("stop","metadata_shape");}
    const metadata_sha256=sha(metadata_json);
    if(seen.has(metadata_sha256))return failure("stop","metadata_duplicate");
    seen.add(metadata_sha256);items.push({metadata_sha256,metadata_json});
  }
  return {outcome:"success",reason:"metadata_only",body_bytes:bytes.length,body_sha256:sha(bytes),items,next_cursor_sha256:parsed.next_cursor_sha256};
}
// Private controller must represent trusted internal capability. It obtains
// exact plan/policy/checkpoint from reviewed custody, reserves the exact CAS
// generation, and attaches independently controlled receipt trust, not a
// caller assertion or a new manual signature for each network response.
async function runPrivate(controller,transport,parseMetadata,clock){
  let approved;try{approved=await controller.takeApprovedPlan();}catch{return hold("controller_unavailable");}
  if(!approved||typeof approved.plan_bytes!=="string"||sha(approved.plan_bytes)!==approved.plan_sha256)return hold("missing_trusted_plan");
  let p;
  try{p=JSON.parse(approved.plan_bytes);}catch{return hold("plan_invalid");}
  const now=clock(),policy=approved.policy,checkpoint=approved.checkpoint;
  if(!integer(now)||!boundPlan(p,now)||!policy||policy.policy_sha256!==p.policy_sha256||!supported.has(policy.content_type)||
     !integer(policy.max_duration_ms)||policy.max_duration_ms<1||policy.max_duration_ms>10000||
     !checkpoint||checkpoint.source!==p.source||!(checkpoint.cursor_sha256===null||hex(checkpoint.cursor_sha256))){
    return hold("plan_policy_checkpoint_invalid");
  }
  // Reserve before *any* transport. If CAS fails, never contact source.
  let reserved;try{reserved=await controller.reserve(approved.plan_bytes);}catch{return hold("reservation_uncertain");}
  if(!reserved||reserved.status!=="ReservedOnly"||reserved.request_id!==p.request_id||!integer(reserved.generation)||reserved.generation===0){
    return hold("reservation_rejected_or_uncertain");
  }
  let result,timer;
  const abort=new AbortController();
  try{
    const ms=Math.min(policy.max_duration_ms,Math.max(0,(p.valid_before_utc-clock())*1000));
    if(ms<=0)result=failure("uncertain","expired_after_reservation");
    else {
      const deadline=new Promise(resolve=>{timer=setTimeout(()=>{abort.abort();resolve(failure("uncertain","timeout"));},ms);});
      result=await Promise.race([perform(p,policy,checkpoint,transport,parseMetadata,abort.signal),deadline]);
    }
  }catch{result=failure("uncertain","transport_uncertain");}
  finally{clearTimeout(timer);abort.abort();}
  const receipt={schema:1,source:p.source,request_id:p.request_id,generation:reserved.generation,outcome:result.outcome,
    body_bytes:result.body_bytes,body_sha256:result.body_sha256,previous_cursor_sha256:checkpoint.cursor_sha256,
    next_cursor_sha256:Object.hasOwn(result,"next_cursor_sha256")?result.next_cursor_sha256:checkpoint.cursor_sha256,items:result.items};
  const exactBytes=JSON.stringify(receipt);
  // Private internal generated receipt, independent controller verifies binding
  // and commits whole batch. Do not expose receipt authority or retry.
  let committed;
  try{committed=await controller.commitGeneratedReceipt(exactBytes,result.reason);}catch{return hold("completion_uncertain");}
  if(!committed||committed.status!=="PrivateReceiptCommitted"||committed.request_id!==p.request_id||committed.generation!==reserved.generation){
    return hold(result.outcome==="success"||result.outcome==="not_modified"?"completion_uncertain":result.reason);
  }
  return result.outcome==="success"||result.outcome==="not_modified"?
    {status:"PrivateReceiptCommitted",request_id:p.request_id,generation:reserved.generation}:hold(result.reason);
}
// Local operator only: the fixed reviewed draft cannot grant production
// authority. Transport is provided only by the separately gated local driver.
export async function runLocalGazetteVolatileOnce(controller, transport, parseMetadata, clock) {
  const approved=await controller.takeApprovedPlan();
  const p=JSON.parse(approved.plan_bytes);
  if(p.policy_sha256!=="bdd9a434d5eb58e42f79011ccbe7faaae0644b8c418b01accafa212ddb00b145"||
     p.source!=="gazette_rss"||p.mode!=="rss_metadata"||
     p.exact_url!=="https://congbao.chinhphu.vn/cac-van-ban-moi-ban-hanh.rss"||
     p.daily_cap!==1||p.interval_seconds!==3600||p.retain_seconds!==3600||
     p.max_response_bytes!==1048576||p.max_items!==50) return hold("local_draft_scope");
  return runPrivate(Object.freeze({...controller,takeApprovedPlan:()=>approved}),transport,parseMetadata,clock);
}
async function selfTest(){
  const {default:assert}=await import("node:assert/strict");
  const now=200000,hash=x=>x.repeat(64);
  const plan={schema:1,source:"gazette_rss",policy_sha256:hash("a"),approval_sha256:hash("b"),method:"GET",
    exact_url:"https://congbao.chinhphu.vn/cac-van-ban-moi-ban-hanh.rss",mode:"rss_metadata",request_id:hash("c"),
    planned_at_utc:now,valid_before_utc:now+60,max_response_bytes:128,max_items:2};
  const plan_bytes=JSON.stringify(plan);
  const run=async(kind,conditional=false)=>{
    const order=[];let receipt;
    const previous=conditional?hash("d"):null;
    const controller={
      async takeApprovedPlan(){return {plan_bytes,plan_sha256:sha(plan_bytes),policy:{policy_sha256:plan.policy_sha256,
        content_type:"application/rss+xml",max_duration_ms:kind==="timeout"?5:1000,conditional_allowed:conditional},
        checkpoint:{source:plan.source,cursor_sha256:previous,conditional:conditional?{source:plan.source,cursor_sha256:previous,etag:'"fixture"'}:null}};},
      async reserve(raw){order.push("reserve");assert.equal(raw,plan_bytes);return kind==="reserve-denied"?hold("denied"):{status:"ReservedOnly",request_id:plan.request_id,generation:9};},
      async commitGeneratedReceipt(raw,reason){order.push("commit");receipt=JSON.parse(raw);assert.equal(receipt.generation,9);
        assert.equal(receipt.previous_cursor_sha256,previous);assert.equal(receipt.request_id,plan.request_id);
        assert.ok(reason);return ["success","not_modified"].includes(receipt.outcome)?
          {status:"PrivateReceiptCommitted",request_id:plan.request_id,generation:9}:hold("stop");}
    };
    const transport=async req=>{
      order.push("request");assert.equal(req.url,plan.exact_url);assert.equal(req.method,"GET");assert.equal(req.redirect,"error");
      assert.equal(req.headers["If-None-Match"],conditional?'"fixture"':undefined);
      if(kind==="timeout")return new Promise((_,reject)=>req.signal.addEventListener("abort",()=>reject(Error("aborted")),{once:true}));
      let status=kind==="auth"?403:kind==="rate"?429:kind==="304"?304:200;
      let data=["cap","stream-cap"].includes(kind)?"x".repeat(129):kind==="dtd"?"<!DOCTYPE rss [<!ENTITY a SYSTEM \"file:///blocked\">]><rss/>":"<rss>synthetic</rss>";
      return {status,url:kind==="redirect"?"https://example.invalid/":plan.exact_url,redirected:kind==="redirect",
        headers:new Headers({"content-type":"application/rss+xml",...(kind==="stream-cap"?{}:{"content-length":String(status===304?0:Buffer.byteLength(data))})}),
        body:status===304?null:new ReadableStream({start(c){c.enqueue(Buffer.from(data));c.close();}})};
    };
    const parse=async o=>{order.push("parse");assert.ok(o.bytes.length<=128);return {metadata_json:kind==="malformed"?["not JSON"]:[JSON.stringify({fixture:1})],next_cursor_sha256:hash("e")};};
    const output=await runPrivate(controller,transport,parse,()=>now);
    return {order,receipt,output};
  };
  assert.equal(acquireDisabled().status,"HOLD");
  let a=await run("normal");assert.deepEqual(a.order,["reserve","request","parse","commit"]);assert.equal(a.receipt.outcome,"success");assert.equal(a.output.status,"PrivateReceiptCommitted");
  a=await run("reserve-denied");assert.deepEqual(a.order,["reserve"]);
  a=await run("304",true);assert.deepEqual(a.order,["reserve","request","commit"]);assert.equal(a.receipt.outcome,"not_modified");assert.equal(a.receipt.next_cursor_sha256,hash("d"));
  for(const [kind,outcome] of [["cap","stop"],["stream-cap","stop"],["dtd","stop"],["auth","auth"],["rate","rate"],["redirect","stop"],["timeout","uncertain"],["304","stop"],["malformed","stop"]]){
    a=await run(kind);assert.equal(a.output.status,"HOLD");assert.equal(a.receipt.outcome,outcome);assert.equal(a.receipt.items.length,0);
    assert.equal(a.receipt.next_cursor_sha256,null);assert.equal(a.receipt.body_sha256,null);
    assert.equal(a.order.filter(x=>x==="request").length,1);assert.equal(a.order.at(-1),"commit");
  }
  console.log("PASS disabled bridge fixture: reserve order, exact GET, bounded cap, 304, auth/rate/redirect/malformed stop, timeout uncertainty, no retry/partial items");
}
if(process.argv[1]&&import.meta.url===pathToFileURL(process.argv[1]).href&&process.argv[2]==="--self-test")await selfTest();
