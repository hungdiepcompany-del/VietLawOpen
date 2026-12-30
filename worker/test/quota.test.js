import { strict as assert } from "node:assert";
import { test } from "node:test";
import { DatabaseSync } from "node:sqlite";
import { Quota } from "../src/quota.js";

function setup(now=Date.parse("2026-12-30T05:00:00Z")) {
  const db=new DatabaseSync(":memory:");
  const sql={exec(query,...args){
    const s=db.prepare(query);
    const rows=/^\s*SELECT/i.test(query)?s.all(...args):(s.run(...args),[]);
    return {toArray:()=>rows};
  }};
  const storage={sql,transactionSync(f){db.exec("BEGIN");try{const v=f();db.exec("COMMIT");return v;}catch(e){db.exec("ROLLBACK");throw e;}}};
  const ctx={storage,blockConcurrencyWhile:f=>f()};
  const env={};
  const q=new Quota(ctx,env);
  const proof=(time=now,consumed=0)=>({day:new Date(time).toISOString().slice(0,10),checked_at:new Date(time).toISOString(),
    plan:"free",model:"@cf/aisingapore/gemma-sea-lion-v4-27b-it",consumed_neurons:consumed,
    account_plan_verified_free:true,model_available:true});
  const hash=i=>i.toString(16).padStart(64,"0");
  const request=(i,prompt=i,source=i)=>({dispatch_id:hash(i),source_sha256:hash(source),prompt_sha256:hash(prompt)});
  return {db,ctx,env,q,now,proof,request};
}
test("missing, stale, wrong plan/model and false availability are denied",()=>{
  const {q,env,now,proof,request}=setup();
  assert.equal(q.reserve(request(1),now).status,503);
  for(const p of [proof(now-300001),{...proof(),plan:"paid"},{...proof(),model:"unknown"},{...proof(),model_available:false}]) {
    env.ACCOUNT_FREE_PROOF_JSON=JSON.stringify(p);
    assert.equal(q.reserve(request(1),now).status,503);
  }
});
test("six reservations survive reconstruction; seventh and duplicate never dispatch",()=>{
  const {q,ctx,env,now,proof,request}=setup();
  env.ACCOUNT_FREE_PROOF_JSON=JSON.stringify(proof());
  for(let i=1;i<=6;i++) assert.equal(q.reserve(request(i),now).status,200);
  const restarted=new Quota(ctx,env);
  assert.equal(restarted.reserve(request(7),now).status,429);
  assert.equal(restarted.reserve(request(1),now).status,409);
  assert.equal(restarted.reserve(request(9,1,1),now).status,409);
  assert.equal(restarted.reserve({...request(9),cost:0},now).status,400);
});
test("shared highwater cannot decrease and no failure refunds",()=>{
  const {q,env,now,proof,request}=setup();
  env.ACCOUNT_FREE_PROOF_JSON=JSON.stringify(proof(now,8700));
  assert.equal(q.reserve(request(1),now).status,200);
  env.ACCOUNT_FREE_PROOF_JSON=JSON.stringify(proof(now,0));
  assert.equal(q.reserve(request(2),now).status,429);
  assert.equal(q.finish({reservation_id:request(1).dispatch_id,outcome:"authorization"},now).status,200);
  assert.equal(q.finish({reservation_id:request(1).dispatch_id,outcome:"authorization"},now).status,200);
  assert.equal(q.finish({reservation_id:request(1).dispatch_id,outcome:"success"},now).status,409);
  assert.equal(q.reserve(request(3),now).status,429);
});
test("new UTC day requires new proof; prior pending held and persistent duplicate denied",()=>{
  const {q,env,now,proof,request}=setup();
  env.ACCOUNT_FREE_PROOF_JSON=JSON.stringify(proof());
  for(let i=1;i<=6;i++) assert.equal(q.reserve(request(i),now).status,200);
  const next=now+86400000;
  assert.equal(q.reserve(request(7),next).status,503);
  env.ACCOUNT_FREE_PROOF_JSON=JSON.stringify(proof(next));
  assert.equal(q.reserve(request(7),next).status,429);
  assert.equal(q.reserve(request(1),next).status,409);
});
test("private proof HTTP route rejects absent admin secret, accepts authenticated fresh proof",async()=>{
  const {q,env,proof,request}=setup();
  const now=Date.now();
  const payload=proof(now);
  const req=token=>new Request("https://quota.internal/proof",{method:"POST",headers:token?{authorization:"Bearer "+token}:{},body:JSON.stringify(payload)});
  assert.equal((await q.fetch(req())).status,403);
  env.ADMIN_BEARER_SECRET="x".repeat(40);
  assert.equal((await q.fetch(req("y".repeat(40)))).status,403);
  assert.equal((await q.fetch(req(env.ADMIN_BEARER_SECRET))).status,200);
  const res=await q.fetch(new Request("https://quota.internal/reserve",{method:"POST",body:JSON.stringify(request(1))}));
  // A deterministic midnight-boundary guard may legitimately defer.
  assert.ok([200,429].includes(res.status));
});

test("authorization block is persistent across day and proof refresh", () => {
  const now=Date.parse("2026-12-30T12:00:00Z");
  const {q,ctx,env,proof,request}=setup(now);
  env.ACCOUNT_FREE_PROOF_JSON=JSON.stringify(proof(now,0));
  assert.equal(q.reserve(request(1),now).status,200);
  assert.equal(q.finish({reservation_id:request(1).dispatch_id,outcome:"authorization"},now).status,200);
  const next=Date.parse("2026-12-31T12:00:00Z");
  env.ACCOUNT_FREE_PROOF_JSON=JSON.stringify(proof(next,0));
  assert.equal(new Quota(ctx,env).reserve(request(2),next).status,429);
});
