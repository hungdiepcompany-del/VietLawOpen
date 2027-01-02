// Offline discovery journal/CAS adapter. No HTTP, Worker binding, scheduler,
// credential or publication. All plan/receipt bytes are private.
import {createHash} from "node:crypto";
import {pathToFileURL} from "node:url";

const DAY=86400,FRESH=300,MAX_ATTEMPTS=1024;
const SOURCES=new Set(["government","khanh_hoa","hue","gazette_rss"]);
const FINAL=new Set(["success","not_modified","auth","rate","uncertain","stop"]);
const STOP=new Set(["auth","rate","uncertain","stop"]);
const EMPTY=Object.freeze([]);
const sha=b=>createHash("sha256").update(b).digest("hex");
const hex=s=>typeof s==="string"&&/^[0-9a-f]{64}$/.test(s);
const integer=n=>Number.isSafeInteger(n)&&n>=0;
const stamp=n=>integer(n)&&n<=253402300799;
const exact=(o,keys)=>o&&typeof o==="object"&&!Array.isArray(o)&&Object.keys(o).length===keys.length&&keys.every(k=>Object.hasOwn(o,k));
const hold=reason=>({status:"HOLD",reason});
function trustedJSON(raw,pins,limit){
  if(typeof raw!=="string"||Buffer.byteLength(raw)>limit||!pins.includes(sha(raw)))return null;
  try{return JSON.parse(raw);}catch{return null;}
}
const planKeys=["schema","source","policy_sha256","planned_at_utc","valid_before_utc","interval_seconds","daily_cap","exact_url","method","mode","attribution","retain_seconds","max_response_bytes","max_items","approval_sha256","expected_journal_sha256","expected_journal_revision","request_id"];
const receiptKeys=["schema","source","request_id","generation","outcome","body_bytes","body_sha256","previous_cursor_sha256","next_cursor_sha256","items"];
const requestID=p=>sha("discovery-v1|"+p.policy_sha256+"|"+p.approval_sha256+"|"+Math.floor(p.planned_at_utc/p.interval_seconds));
function validPlan(p,now){
  if(!exact(p,planKeys)||p.schema!==1||!SOURCES.has(p.source)||p.method!=="GET"||
     !hex(p.policy_sha256)||!hex(p.approval_sha256)||!hex(p.request_id)||!hex(p.expected_journal_sha256)||
     !stamp(p.planned_at_utc)||!stamp(p.valid_before_utc)||p.planned_at_utc>now||p.valid_before_utc<=now||
     !integer(p.interval_seconds)||p.interval_seconds<(p.source==="gazette_rss"?3600:600)||p.interval_seconds>DAY||
     !integer(p.daily_cap)||p.daily_cap<1||p.daily_cap>(p.source==="gazette_rss"?24:6)||
     !integer(p.max_items)||p.max_items<1||p.max_items>(p.source==="gazette_rss"?50:1)||
     !integer(p.max_response_bytes)||p.max_response_bytes<1||p.max_response_bytes>1048576||
     !integer(p.retain_seconds)||p.retain_seconds<1||p.retain_seconds>DAY||
     !integer(p.expected_journal_revision)||p.expected_journal_revision<1||
     typeof p.attribution!=="string"||!p.attribution.trim()||p.attribution.length>512||
     typeof p.exact_url!=="string"||!p.exact_url.startsWith("https://")||p.exact_url.length>2048||
     p.mode!==(p.source==="gazette_rss"?"rss_metadata":"exact_metadata")||
     Math.floor(p.planned_at_utc/DAY)!==Math.floor(now/DAY)||
     Math.floor(p.planned_at_utc/p.interval_seconds)!==Math.floor(now/p.interval_seconds)||
     p.valid_before_utc>Math.min((Math.floor(now/DAY)+1)*DAY,(Math.floor(now/p.interval_seconds)+1)*p.interval_seconds)||
     requestID(p)!==p.request_id)return false;
  return true;
}
class JournalCore{
  constructor(storage,authority,clock){
    this.storage=storage;this.sql=storage.sql;this.authority=authority;this.clock=clock;
    storage.transactionSync(()=>{
      this.sql.exec("CREATE TABLE IF NOT EXISTS discovery_control(id INTEGER PRIMARY KEY CHECK(id=1),revision INTEGER NOT NULL,complete_through_utc INTEGER NOT NULL)");
      this.sql.exec("INSERT OR IGNORE INTO discovery_control VALUES (1,0,0)");
      this.sql.exec("CREATE TABLE IF NOT EXISTS discovery_attempt(seq INTEGER PRIMARY KEY,request_id TEXT UNIQUE NOT NULL,source TEXT NOT NULL,approval_sha256 TEXT NOT NULL,reserved_at_utc INTEGER NOT NULL,outcome TEXT NOT NULL,generation INTEGER UNIQUE NOT NULL,plan_json TEXT NOT NULL,plan_sha256 TEXT NOT NULL)");
      this.sql.exec("CREATE TABLE IF NOT EXISTS discovery_cursor(source TEXT PRIMARY KEY,cursor_sha256 TEXT,last_checked_utc INTEGER NOT NULL)");
      this.sql.exec("CREATE TABLE IF NOT EXISTS discovery_receipt(request_id TEXT PRIMARY KEY,generation INTEGER NOT NULL,receipt_sha256 TEXT NOT NULL,receipt_json TEXT NOT NULL,finished_at_utc INTEGER NOT NULL,retain_until_utc INTEGER NOT NULL)");
      this.sql.exec("CREATE TABLE IF NOT EXISTS discovery_item(request_id TEXT NOT NULL,ordinal INTEGER NOT NULL,metadata_sha256 TEXT NOT NULL,metadata_json TEXT NOT NULL,retain_until_utc INTEGER NOT NULL,PRIMARY KEY(request_id,ordinal),UNIQUE(request_id,metadata_sha256))");
    });
  }
  rows(q,...a){return this.sql.exec(q,...a).toArray();}
  control(){return this.rows("SELECT revision,complete_through_utc FROM discovery_control WHERE id=1")[0];}
  snapshotBytes(){
    const c=this.control();
    const attempts=this.rows("SELECT source,approval_sha256,request_id,reserved_at_utc,outcome FROM discovery_attempt ORDER BY seq");
    return JSON.stringify({schema:1,revision:c.revision,complete_through_utc:c.complete_through_utc,attempts});
  }
  bump(now){
    const c=this.control();
    if(!stamp(now)||now<c.complete_through_utc||!integer(c.revision)||c.revision>=Number.MAX_SAFE_INTEGER-1)throw Error("clock/revision");
    const rev=c.revision+1;
    this.sql.exec("UPDATE discovery_control SET revision=?,complete_through_utc=? WHERE id=1",rev,now);
    return rev;
  }
  transact(action){try{return this.storage.transactionSync(action);}catch{return hold("transaction_failed");}}
  snapshot(){
    return this.transact(()=>{
      const now=this.clock();
      if(this.rows("SELECT seq FROM discovery_attempt LIMIT 1025").length>=MAX_ATTEMPTS)return hold("journal_saturation");
      this.bump(now);const json=this.snapshotBytes();return {status:"SnapshotOnly",json,sha256:sha(json)};
    });
  }
  reserve(raw){
    const p=trustedJSON(raw,this.authority.plans,8192);if(!p)return hold("plan_not_authorized");
    return this.transact(()=>{
      const now=this.clock(),c=this.control(),journal=this.snapshotBytes();
      if(!stamp(now)||!validPlan(p,now)||now<c.complete_through_utc||now-c.complete_through_utc>FRESH||
         Math.floor(c.complete_through_utc/DAY)!==Math.floor(now/DAY)||p.valid_before_utc>c.complete_through_utc+FRESH+1||
         p.expected_journal_revision!==c.revision||p.expected_journal_sha256!==sha(journal))return hold("stale_or_invalid_plan");
      const attempts=JSON.parse(journal).attempts;
      if(attempts.length>=MAX_ATTEMPTS)return hold("journal_saturation");
      if(attempts.some(r=>r.request_id===p.request_id))return hold("replay");
      if(attempts.some(r=>r.outcome==="reserved"))return hold("in_flight");
      if(attempts.some(r=>STOP.has(r.outcome)))return hold("previous_stop");
      if(attempts.some(r=>r.source===p.source&&now-r.reserved_at_utc<p.interval_seconds)||
         attempts.filter(r=>r.source===p.source&&Math.floor(r.reserved_at_utc/DAY)===Math.floor(now/DAY)).length>=p.daily_cap)return hold("rate_budget");
      const generation=this.bump(now);
      this.sql.exec("INSERT INTO discovery_attempt(seq,request_id,source,approval_sha256,reserved_at_utc,outcome,generation,plan_json,plan_sha256) VALUES(?,?,?,?,?,?,?,?,?)",
        generation,p.request_id,p.source,p.approval_sha256,now,"reserved",generation,raw,sha(raw));
      return {status:"ReservedOnly",request_id:p.request_id,generation};
    });
  }
  complete(raw){
    const r=trustedJSON(raw,this.authority.receipts,2*1048576);
    if(!exact(r,receiptKeys)||r.schema!==1||!SOURCES.has(r.source)||!hex(r.request_id)||
       !integer(r.generation)||!FINAL.has(r.outcome)||!integer(r.body_bytes)||
       !(r.previous_cursor_sha256===null||hex(r.previous_cursor_sha256))||
       !(r.next_cursor_sha256===null||hex(r.next_cursor_sha256))||!Array.isArray(r.items))return hold("receipt_not_authorized_or_invalid");
    return this.transact(()=>{
      const now=this.clock(),a=this.rows("SELECT * FROM discovery_attempt WHERE request_id=?",r.request_id)[0];
      if(!stamp(now)||!a||a.generation!==r.generation||a.source!==r.source||a.outcome!=="reserved"||now<a.reserved_at_utc||
         sha(a.plan_json)!==a.plan_sha256)return hold("stale_or_wrong_attempt");
      const p=JSON.parse(a.plan_json);
      if(now>=p.valid_before_utc){
        this.sql.exec("UPDATE discovery_attempt SET outcome='uncertain' WHERE request_id=?",r.request_id);
        this.bump(now);return hold("expired_reservation_uncertain");
      }
      const cursor=this.rows("SELECT cursor_sha256 FROM discovery_cursor WHERE source=?",r.source)[0]?.cursor_sha256??null;
      if(cursor!==r.previous_cursor_sha256)return hold("cursor_cas");
      const failure=STOP.has(r.outcome);
      if(r.outcome==="success"){
        if(r.body_bytes<1||r.body_bytes>p.max_response_bytes||!hex(r.body_sha256)||r.items.length>p.max_items)return hold("invalid_batch");
      }else if(r.items.length!==0||r.body_bytes!==0||r.next_cursor_sha256!==cursor||
          (r.outcome==="not_modified"?r.body_sha256!==sha(""):r.body_sha256!==null))return hold("invalid_no_body_receipt");
      let total=0;const seen=new Set();
      for(const item of r.items){
        // Opaque metadata-only receipt bytes from the independently trusted
        // collector; this store never interprets or admits them as legal text.
        if(!exact(item,["metadata_sha256","metadata_json"])||!hex(item.metadata_sha256)||
           typeof item.metadata_json!=="string"||!item.metadata_json.length||sha(item.metadata_json)!==item.metadata_sha256||
           seen.has(item.metadata_sha256))return hold("invalid_batch_item");
        try{const value=JSON.parse(item.metadata_json);if(!value||typeof value!=="object"||Array.isArray(value))return hold("invalid_metadata_json");}catch{return hold("invalid_metadata_json");}
        seen.add(item.metadata_sha256);total+=Buffer.byteLength(item.metadata_json);
      }
      if(total>Math.min(262144,p.max_response_bytes))return hold("metadata_bound");
      // All receipts and cursor changes share this transaction. A failed
      // insert leaves the old cursor and unresolved reservation intact.
      for(let i=0;i<r.items.length;i++){
        const item=r.items[i];this.sql.exec("INSERT INTO discovery_item VALUES(?,?,?,?,?)",r.request_id,i,item.metadata_sha256,item.metadata_json,now+p.retain_seconds);
      }
      this.sql.exec("INSERT INTO discovery_receipt VALUES(?,?,?,?,?,?)",r.request_id,r.generation,sha(raw),raw,now,now+p.retain_seconds);
      if(!failure)this.sql.exec("INSERT INTO discovery_cursor VALUES(?,?,?) ON CONFLICT(source) DO UPDATE SET cursor_sha256=excluded.cursor_sha256,last_checked_utc=excluded.last_checked_utc",r.source,r.next_cursor_sha256,now);
      this.sql.exec("UPDATE discovery_attempt SET outcome=? WHERE request_id=?",r.outcome==="not_modified"?"success":r.outcome,r.request_id);
      this.bump(now);return failure?hold("receipt_stop_latched"):{status:"PrivateReceiptCommitted",request_id:r.request_id,generation:r.generation};
    });
  }
}
// Production factory has no enabled internal plan or receipt trust. This module
// is not registered with Wrangler; no caller may provide its authority.
export function createDisabledDiscoveryJournal(storage){
  const core=new JournalCore(storage,{plans:EMPTY,receipts:EMPTY},()=>Math.floor(Date.now()/1000));
  return Object.freeze({snapshot:()=>core.snapshot(),reserve:b=>core.reserve(b),complete:b=>core.complete(b)});
}

// Local-only, ephemeral first observation. Never exports JournalCore or a
// reusable authority; production createDisabledDiscoveryJournal is unchanged.
export async function openLocalGazetteVolatileJournal(policy, approvalSha, deadline, clock) {
  const pin="bdd9a434d5eb58e42f79011ccbe7faaae0644b8c418b01accafa212ddb00b145";
  const now=clock();
  if(sha(policy)!==pin||!hex(approvalSha)||!stamp(deadline)||deadline<=now||deadline-now>300)throw Error("draft_scope");
  const p=JSON.parse(policy);
  const {DatabaseSync}=await import("node:sqlite");
  const db=new DatabaseSync(":memory:"),plans=[],receipts=[];
  const storage={sql:{exec(q,...a){const st=db.prepare(q);if(q.startsWith("SELECT")){const rows=st.all(...a);return {toArray:()=>rows};}st.run(...a);return {toArray:()=>[]};}},
    transactionSync(fn){db.exec("BEGIN IMMEDIATE");try{const r=fn();db.exec("COMMIT");return r;}catch(e){db.exec("ROLLBACK");throw e;}}};
  const core=new JournalCore(storage,{plans,receipts},clock);
  try {
    const snap=core.snapshot();
    if(snap.status!=="SnapshotOnly")throw Error("snapshot");
    const j=JSON.parse(snap.json),at=clock();
    const plan={schema:1,source:"gazette_rss",policy_sha256:pin,planned_at_utc:at,
      valid_before_utc:Math.min(deadline,(Math.floor(at/DAY)+1)*DAY,(Math.floor(at/3600)+1)*3600,at+60),
      interval_seconds:3600,daily_cap:1,exact_url:p.exact_url,method:"GET",mode:"rss_metadata",
      attribution:p.attribution,retain_seconds:3600,max_response_bytes:1048576,max_items:50,
      approval_sha256:approvalSha,expected_journal_sha256:snap.sha256,expected_journal_revision:j.revision,request_id:""};
    plan.request_id=requestID(plan);
    const plan_bytes=JSON.stringify(plan);
    plans.push(sha(plan_bytes));
    let reserved=false,finished=false,closed=false;
    return Object.freeze({
      takeApprovedPlan(){return {plan_bytes,plan_sha256:sha(plan_bytes),
        policy:{policy_sha256:pin,content_type:"text/xml",max_duration_ms:10000,conditional_allowed:false},
        checkpoint:{source:"gazette_rss",cursor_sha256:null}};},
      reserve(raw){if(closed||reserved||raw!==plan_bytes)return hold("one_shot_stop");const r=core.reserve(raw);reserved=r.status==="ReservedOnly";return r;},
      commitGeneratedReceipt(raw){if(closed||!reserved||finished)return hold("one_shot_stop");finished=true;receipts.push(sha(raw));return core.complete(raw);},
      close(){if(!closed){closed=true;plans.length=0;receipts.length=0;db.close();}}
    });
  }catch(e){db.close();throw e;}
}
// Direct command is a purely synthetic fixture (one isolated in-memory store).
// No runtime test authority is exported, no external service is contacted.
async function selfTest(){
  const {DatabaseSync}=await import("node:sqlite");
  const {default:assert}=await import("node:assert/strict");
  const db=new DatabaseSync(":memory:");
  let failOrdinal=false;
  const storage={
    sql:{exec(q,...args){
      if(failOrdinal&&q.startsWith("INSERT INTO discovery_item")&&args[1]===1)throw Error("synthetic insert failure");
      const st=db.prepare(q);
      if(q.startsWith("SELECT")){const rows=st.all(...args);return {toArray:()=>rows};}
      st.run(...args);return {toArray:()=>[]};
    }},
    transactionSync(fn){db.exec("BEGIN IMMEDIATE");try{const r=fn();db.exec("COMMIT");return r;}catch(e){db.exec("ROLLBACK");throw e;}}
  };
  const plans=[],receipts=[];let now=DAY*20000+7200;
  const core=new JournalCore(storage,{plans,receipts},()=>now);
  const hash=ch=>ch.repeat(64), source="gazette_rss", approval=hash("a");
  const candidate=()=>{
    const snap=core.snapshot();assert.equal(snap.status,"SnapshotOnly");
    const j=JSON.parse(snap.json);
    const p={schema:1,source,policy_sha256:hash("b"),planned_at_utc:now,valid_before_utc:now+60,interval_seconds:3600,daily_cap:6,
      exact_url:"https://congbao.chinhphu.vn/cac-van-ban-moi-ban-hanh.rss",method:"GET",mode:"rss_metadata",attribution:"Synthetic",retain_seconds:3600,
      max_response_bytes:4096,max_items:2,approval_sha256:approval,expected_journal_sha256:snap.sha256,expected_journal_revision:j.revision,request_id:""};
    p.request_id=requestID(p);const raw=JSON.stringify(p);plans.push(sha(raw));return {p,raw};
  };
  const item=x=>({metadata_json:JSON.stringify({synthetic:x}),metadata_sha256:sha(JSON.stringify({synthetic:x}))});
  const makeReceipt=(p,res,outcome,prev,next,items)=>({schema:1,source,request_id:p.request_id,generation:res.generation,outcome,
    body_bytes:outcome==="success"?1024:0,body_sha256:outcome==="success"?hash("c"):outcome==="not_modified"?sha(""):null,
    previous_cursor_sha256:prev,next_cursor_sha256:next,items});
  const accept=r=>{const raw=JSON.stringify(r);receipts.push(sha(raw));return core.complete(raw);};
  const superseded=candidate();const first=candidate();assert.equal(core.reserve(superseded.raw).reason,"stale_or_invalid_plan");assert.equal(createDisabledDiscoveryJournal(storage).reserve(first.raw).status,"HOLD");
  const a=core.reserve(first.raw);assert.equal(a.status,"ReservedOnly");assert.equal(core.reserve(first.raw).status,"HOLD");
  assert.equal(accept(makeReceipt(first.p,{generation:a.generation+1},"success",null,hash("d"),[item(1)])).status,"HOLD");
  const firstReceipt=makeReceipt(first.p,a,"success",null,hash("d"),[item(1)]);
  assert.equal(accept(firstReceipt).status,"PrivateReceiptCommitted");
  assert.equal(accept(firstReceipt).status,"HOLD");
  now+=3600;const second=candidate();const b=core.reserve(second.raw);assert.equal(b.status,"ReservedOnly");
  assert.equal(accept(makeReceipt(second.p,b,"not_modified",hash("d"),hash("d"),[])).status,"PrivateReceiptCommitted");
  assert.deepEqual({...core.rows("SELECT cursor_sha256,last_checked_utc FROM discovery_cursor WHERE source=?",source)[0]},{cursor_sha256:hash("d"),last_checked_utc:now});
  now+=3600;const third=candidate();const c=core.reserve(third.raw);assert.equal(c.status,"ReservedOnly");
  const thirdReceipt=makeReceipt(third.p,c,"success",hash("d"),hash("e"),[item(2),item(3)]);
  failOrdinal=true;assert.equal(accept(thirdReceipt).reason,"transaction_failed");failOrdinal=false;
  assert.equal(core.rows("SELECT * FROM discovery_item").length,1);
  assert.equal(core.rows("SELECT * FROM discovery_receipt").length,2);
  assert.equal(core.rows("SELECT cursor_sha256 FROM discovery_cursor WHERE source=?",source)[0].cursor_sha256,hash("d"));
  assert.equal(core.rows("SELECT outcome FROM discovery_attempt WHERE request_id=?",third.p.request_id)[0].outcome,"reserved");
  now+=61;assert.equal(accept(thirdReceipt).reason,"expired_reservation_uncertain");
  now+=3600;const fourth=candidate();assert.equal(core.reserve(fourth.raw).reason,"previous_stop");
  db.close();console.log("PASS private SQLite fixture: pinned CAS, generation/replay, 304 prior cursor, full batch rollback, expired uncertain stop");
}
if(process.argv[1]&&import.meta.url===pathToFileURL(process.argv[1]).href){
  if(process.argv[2]==="--self-test")await selfTest();
}
