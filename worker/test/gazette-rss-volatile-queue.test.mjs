// One focused local lifecycle fixture. No HTTP or real data.
import test from "node:test";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {createVolatileGazetteQueue} from "../ops/gazette-rss-volatile-queue.mjs";
import {openLocalGazetteVolatileJournal} from "../ops/source-journal.mjs";
import {runLocalGazetteVolatileOnce} from "../ops/source-acquisition-bridge.mjs";

test("one volatile Gazette reservation screens and expires private review",async()=>{
 let now=1000;
 const clock=()=>now;
 const queue=createVolatileGazetteQueue(1005,clock);
 const policy=readFileSync(new URL("../../docs/source-rights/gazette-rss/policy-draft-20270102.json",import.meta.url));
 const journal=await openLocalGazetteVolatileJournal(policy,"a".repeat(64),1005,clock);
 const base={schema:1,source:"gazette_rss",kind:"gazette_notice_candidate_only",legal_status:"unverified",rss_published_raw:"Fri, 01 Jan 2027 00:00:00 GMT"};
 const url=s=>"https://congbao.chinhphu.vn/van-ban/"+s;
 const a={...base,title:"Nghị định số 12/2026/NĐ-CP quy định về thuế giá trị gia tăng",notice_url:url("nghi-dinh-so-12-2026-nd-cp-quy-dinh-ve-thue-gia-tri-gia-tang")};
 const b={...a,title:"Nghị định số 12/2026/NĐ-CP bổ nhiệm ông Fixture Name",notice_url:url("private-name")};
 const c={...a,notice_url:url("other-person")};
 let reserved=false,calls=0;
 const controller={...journal,reserve(raw){const res=journal.reserve(raw);if(res.status==="ReservedOnly")reserved=true;return res;}};
 const transport=async request=>{
   assert.ok(reserved);assert.equal(request.url,"https://congbao.chinhphu.vn/cac-van-ban-moi-ban-hanh.rss");calls++;
   return {status:200,url:request.url,redirected:false,headers:new Headers({"content-type":"text/xml"}),body:new ReadableStream({start(ctrl){ctrl.enqueue(new Uint8Array([60,114,47,62]));ctrl.close();}})};
 };
 const parse=()=>queue.accept({metadata_json:[a,b,c].map(x=>JSON.stringify(x))});
 try{
   const result=await runLocalGazetteVolatileOnce(controller,transport,parse,clock);
   assert.equal(result.status,"PrivateReceiptCommitted");
   assert.equal(queue.count(),1);assert.equal(queue.review(0).title,a.title);assert.equal(queue.review(1),null);
   assert.equal((await runLocalGazetteVolatileOnce(controller,transport,parse,clock)).status,"HOLD");
   assert.equal(calls,1);
   now=1005;assert.equal(queue.count(),0);assert.equal(queue.review(0),null);
 }finally{queue.close();journal.close();}
 assert.throws(()=>queue.accept({metadata_json:[JSON.stringify(a)]}));
});
