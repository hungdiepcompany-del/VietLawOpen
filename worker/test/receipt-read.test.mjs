import test from "node:test";
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {DatabaseSync} from "node:sqlite";
import {createHandler} from "../src/index.js";
import {Quota} from "../src/quota.js";
import {TARGET,QUERY,receiptSignedMessage} from "../src/receipt-read.js";
const h=s=>createHash("sha256").update(s).digest("hex");
const now=Date.parse("2026-12-31T07:30:00Z");
const reserved=Date.parse("2026-12-31T07:05:40.000Z");
test("exact historical signed receipt is SELECT-only and never dispatches",async()=>{
  const old=Date.now;Date.now=()=>now;
  const dbs=[];
  try{
    const key=await crypto.subtle.generateKey({name:"ECDSA",namedCurve:"P-256"},false,["sign","verify"]);
    assert.equal(key.privateKey.extractable,false);
    const {kty,crv,x,y}=await crypto.subtle.exportKey("jwk",key.publicKey);
    const manifest=h("isolated receipt test manifest");
    const binding={schema:1,...TARGET,candidate_manifest_sha256:manifest,lookup_id:h("test receipt"),issued_at_ms:now-1000,expires_at_ms:now+60000,public_jwk:{kty,crv,x,y}};
    const config=async(env,b=binding)=>{
      env.RECEIPT_BINDING_JSON=JSON.stringify(b);env.RECEIPT_BINDING_SHA256=h(env.RECEIPT_BINDING_JSON);
      const signature=await crypto.subtle.sign({name:"ECDSA",hash:"SHA-256"},key.privateKey,new TextEncoder().encode(receiptSignedMessage({...b,binding_sha256:env.RECEIPT_BINDING_SHA256})));
      return Buffer.from(signature).toString("base64url");
    };
    const create=async(kind)=>{
      const db=new DatabaseSync(":memory:");dbs.push(db);
      let readOnly=false,reads=0,writes=0,aiCalls=0;
      const sql={exec(q,...a){
        const select=/^\s*SELECT\b/i.test(q);
        if(readOnly){if(!select){writes++;throw Error("receipt attempted write");}reads++;if(kind==="query-error")throw Error("synthetic query failure");}
        const st=db.prepare(q),rows=select?st.all(...a):(st.run(...a),[]);
        return {toArray:()=>rows};
      }};
      const ctx={storage:{sql,transactionSync(fn){if(readOnly){writes++;throw Error("receipt attempted transaction");}db.exec("BEGIN");try{const v=fn();db.exec("COMMIT");return v;}catch(e){db.exec("ROLLBACK");throw e;}}},
        blockConcurrencyWhile:fn=>{if(readOnly){writes++;throw Error("receipt attempted init");}return fn();}};
      if(kind!=="missing"){
        new Quota(ctx,{});
        if(["singleton-absent","singleton-orphan","singleton-inconsistent"].includes(kind))db.exec("DROP TABLE one_shot_claim");
        if(kind==="reservation-absent")db.exec("DROP TABLE reservation");
        if(kind==="wrong-schema")db.exec("DROP TABLE one_shot_claim; CREATE TABLE one_shot_claim (id TEXT PRIMARY KEY,binding_sha256 TEXT,claimed_ms INTEGER)");
        if(["claimed","pending","finished","mismatch","old","bad-finish"].includes(kind)){
          db.prepare("INSERT INTO one_shot_claim VALUES(?,?,?)").run(TARGET.one_shot_id,kind==="mismatch"?h("wrong historical binding"):TARGET.prior_binding_sha256,kind==="old"?reserved-3600000:reserved);
        }
        if(["pending","finished","bad-finish","orphan","singleton-orphan","singleton-inconsistent"].includes(kind)){
          db.prepare("INSERT INTO reservation VALUES(?,?,?,?,?,?,?)").run(TARGET.prompt_sha256,"2026-12-31",kind==="singleton-inconsistent"?h("wrong source"):TARGET.source_sha256,TARGET.prompt_sha256,reserved,kind==="finished"?now-100:kind==="bad-finish"?reserved-1:null,kind==="finished"?"uncertain":kind==="bad-finish"?"success":null);
        }
      }
      readOnly=true;
      const env={RECEIPT_MODE:"signed-read-v1",RECEIPT_CANDIDATE_MANIFEST_SHA256:manifest,ENABLE_INFERENCE:"false",ACCOUNT_PLAN_VERIFIED:"UNVERIFIED",
        INTERNAL_BEARER_SECRET:"x".repeat(48),ADMIN_BEARER_SECRET:"a".repeat(48),
        QUOTA:{idFromName:n=>n,get:()=>q},AI:{run(){aiCalls++;throw Error("AI called");}}};
      const sig=await config(env);const q=new Quota(ctx,env);
      return {db,env,sig,q,reads:()=>reads,writes:()=>writes,aiCalls:()=>aiCalls};
    };
    const handler=createHandler();
    const request=(sig,body=QUERY,path="/receipt",auth=null)=>new Request("https://worker.invalid"+path,{method:"POST",headers:{"content-type":"application/json",...(sig?{"x-vietlaw-receipt-signature":sig}:{}),...(auth?{authorization:"Bearer "+auth}:{})},body});
    const cases=[
      ["missing","Unknown","EXPECTED_SCHEMA_ABSENT"],["reservation-absent","Unknown","EXPECTED_SCHEMA_ABSENT"],
      ["singleton-absent","Unknown","SINGLETON_ABSENT_RESERVATION_SCHEMA_MATCHED"],["singleton-orphan","Unknown","PREEXISTING_RESERVATION"],
      ["singleton-inconsistent","Unknown","ROW_INCONSISTENT"],["query-error","Unknown","QUERY_ERROR"],
      ["wrong-schema","Unknown","EXPECTED_SCHEMA_MISMATCH"],["mismatch","Unknown","ROW_INCONSISTENT"],["old","Unknown","ROW_INCONSISTENT"],
      ["orphan","Unknown","PREEXISTING_RESERVATION"],["bad-finish","Unknown","ROW_INCONSISTENT"],
      ["empty","NoClaim",null],["claimed","ClaimedNoReservation",null],["pending","ReservedPending",null],["finished","Finished",null]];
    for(const [kind,want,reason] of cases){
      const s=await create(kind);
      const response=await handler.fetch(request(s.sig),s.env);
      assert.equal(response.status,200);
      const value=await response.json();assert.equal(value.status,want,kind);assert.equal(value.reason,reason,kind);
      assert.equal(value.reserved_project_neurons,["ReservedPending","Finished"].includes(want)?160:null);
      assert.equal(value.reservation_exists,want==="Unknown"?null:["ReservedPending","Finished"].includes(want));
      assert.equal(value.outcome,want==="Finished"?"uncertain":null);
      assert.equal(s.writes(),0);assert.equal(s.aiCalls(),0);
    }
    const remote=await create("pending");
    for(const [stub,want] of [
      [{fetch:async()=>new Response("denied",{status:403})},"DO_AUTH_OR_BINDING_INVALID"],
      [{fetch:async()=>new Response("broken",{status:503})},"DO_RESPONSE_INVALID"],
      [{fetch:async()=>new Response("not json")},"DO_RESPONSE_INVALID"],
      [{fetch:async()=>{throw Error("unavailable");}},"EXPIRED_OR_UNAVAILABLE"],
      [{fetch:async()=>Response.json({status:"Unknown",reservation_exists:null,reserved_project_neurons:null,outcome:null,reason:"arbitrary"})},"DO_RESPONSE_INVALID"],
    ]){
      const response=await handler.fetch(request(remote.sig),{...remote.env,QUOTA:{...remote.env.QUOTA,get:()=>stub}});
      assert.deepEqual(await response.json(),{status:"Unknown",reservation_exists:null,reserved_project_neurons:null,outcome:null,reason:want});
    }
    const s=await create("pending"),checks=s.reads();
    for(const [req,env] of [
      [request(Buffer.alloc(64).toString("base64url")),s.env],
      [request(s.sig,QUERY+"/"),s.env],
      [request(s.sig,JSON.stringify({one_shot_id:h("other"),prior_binding_sha256:TARGET.prior_binding_sha256})),s.env],
      [request(s.sig,QUERY,"/summarize"),s.env],
      [request(s.sig,QUERY,"/admin/proof"),s.env],
      [request(s.sig,QUERY,"/receipt",s.env.ADMIN_BEARER_SECRET),s.env],
      [request(s.sig),{...s.env,ONE_SHOT_MODE:"signed-v1"}],
      [request(s.sig),{...s.env,ENABLE_INFERENCE:"true"}],
      [request(s.sig),{...s.env,RECEIPT_BINDING_JSON:undefined}],
      [request(s.sig),{...s.env,RECEIPT_CANDIDATE_MANIFEST_SHA256:h("other")}],
    ])assert.notEqual((await handler.fetch(req,env)).status,200);
    assert.notEqual((await handler.fetch(request(await config(s.env,{...binding,expires_at_ms:now-1})),s.env)).status,200);
    assert.notEqual((await handler.fetch(request(await config(s.env,{...binding,source_sha256:h("wrong source")})),s.env)).status,200);
    assert.notEqual((await handler.fetch(request(await config(s.env,{...binding,account_sha256:h("wrong account")})),s.env)).status,200);
    assert.notEqual((await handler.fetch(request(await config(s.env,{...binding,quota_namespace_sha256:h("wrong namespace")})),s.env)).status,200);
    await config(s.env);
    for(const path of ["/reserve","/reserve-one-shot","/finish","/proof"]){
      const res=await s.q.fetch(new Request("https://quota.internal"+path,{method:"POST",body:QUERY}));
      assert.notEqual(res.status,200);
    }
    assert.notEqual((await s.q.fetch(new Request("https://quota.internal/receipt",{method:"POST",body:QUERY}))).status,200);
    assert.equal(s.reads(),checks);assert.equal(s.writes(),0);assert.equal(s.aiCalls(),0);
    assert.equal((await handler.fetch(request(null),{...s.env,RECEIPT_MODE:undefined})).status,404);
  }finally{Date.now=old;dbs.forEach(db=>db.close());}
});
