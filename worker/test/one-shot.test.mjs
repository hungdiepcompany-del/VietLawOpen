import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { createHandler, MODEL } from "../src/index.js";
import { ADMITTED } from "../src/admitted.js";
import { Quota } from "../src/quota.js";
import { signedMessage } from "../src/one-shot.js";

const h=s=>createHash("sha256").update(s).digest("hex");
const b64=b=>Buffer.from(b).toString("base64url");
const source=Object.keys(ADMITTED)[0],item=ADMITTED[source];
const now=Date.parse("2026-12-31T05:00:00Z");
test("isolated signed Free one-shot, unknown meter remains unknown, atomic no replay",async()=>{
  const old=Date.now;Date.now=()=>now;
  const dbs=[];
  try{
    // Test-only ephemeral P-256 private key is never exported or persisted.
    const key=await crypto.subtle.generateKey({name:"ECDSA",namedCurve:"P-256"},false,["sign","verify"]);
    assert.equal(key.privateKey.extractable,false);
    const {kty,crv,x,y}=await crypto.subtle.exportKey("jwk",key.publicKey);
    const manifest=h("synthetic candidate manifest");
    const rawBinding={schema:1,source_sha256:source,prompt_sha256:item.prompt_sha256,document_version_sha256:item.document_version_sha256,
      candidate_manifest_sha256:manifest,one_shot_id:h("test-shot"),account_sha256:h("cf-account:b01223fb07b64c8d64a5c68c1a3b28a7"),
      free_attestation_sha256:h("fixture only, no provider proof"),free_native_hard_stop_verified:true,
      issued_at_ms:now-1000,expires_at_ms:now+60000,public_jwk:{kty,crv,x,y}};
    function setup(){
      const db=new DatabaseSync(":memory:");dbs.push(db);
      const sql={};
      sql.exec=(query,...args)=>{const st=db.prepare(query),rows=/^\s*SELECT/i.test(query)?st.all(...args):(st.run(...args),[]);return {toArray:()=>rows};};
      const storage={sql,transactionSync(fn){db.exec("BEGIN");try{const r=fn();db.exec("COMMIT");return r;}catch(e){db.exec("ROLLBACK");throw e;}}};
      const ctx={storage,blockConcurrencyWhile:fn=>fn()};
      let calls=0;
      const env={INTERNAL_BEARER_SECRET:"x".repeat(48),ADMIN_BEARER_SECRET:"a".repeat(48),ENABLE_INFERENCE:"false",ACCOUNT_PLAN_VERIFIED:"UNVERIFIED",
        ONE_SHOT_MODE:"signed-v1",ONE_SHOT_CANDIDATE_MANIFEST_SHA256:manifest,
        QUOTA:{idFromName:name=>name,get:()=>q},AI:{async run(model,opts){
          calls++;assert.equal(model,MODEL);assert.equal(opts.max_tokens,500);
          return {object:"chat.completion",choices:[{message:{role:"assistant",content:JSON.stringify({bullets:[{text:"Test fixture draft",anchor:item.anchor,exact_supporting_quote:"mỗi người phụ thuộc"}]})},finish_reason:"stop"}],usage:{prompt_tokens:270,completion_tokens:100}};
        }}};
      let q=new Quota(ctx,env);
      return {env,db,q,ctx,calls:()=>calls,restart:()=>{q=new Quota(ctx,env);}};
    }
    async function configure(env,b=rawBinding){
      env.ONE_SHOT_BINDING_JSON=JSON.stringify(b);env.ONE_SHOT_BINDING_SHA256=h(env.ONE_SHOT_BINDING_JSON);
      return b64(await crypto.subtle.sign({name:"ECDSA",hash:"SHA-256"},key.privateKey,new TextEncoder().encode(signedMessage({...b,binding_sha256:env.ONE_SHOT_BINDING_SHA256}))));
    }
    function request(signature,body=JSON.stringify({source_sha256:source}),path="/summarize",auth=null){
      return new Request("https://worker.invalid"+path,{method:"POST",headers:{"content-type":"application/json",...(signature?{"x-vietlaw-one-shot-signature":signature}:{}),...(auth?{authorization:"Bearer "+auth}:{})},body});
    }
    const handler=createHandler();const s=setup();const sig=await configure(s.env);
    for(const [rq,environment] of [
      [request(sig),{...s.env,ENABLE_INFERENCE:"true",ACCOUNT_PLAN_VERIFIED:"FREE"}],
      [request(sig),{...s.env,ONE_SHOT_BINDING_JSON:undefined}],
      [request(sig),{...s.env,ONE_SHOT_BINDING_SHA256:h("wrong pin")}],
      [request(sig),{...s.env,ONE_SHOT_CANDIDATE_MANIFEST_SHA256:h("wrong candidate manifest")}],
      [request(b64(new Uint8Array(64))),s.env],
      [request(sig,JSON.stringify({source_sha256:h("wrong source")})),s.env],
      [request(sig,undefined,"/admin/proof"),s.env],
      [request(null,undefined,"/summarize",s.env.INTERNAL_BEARER_SECRET),s.env],
    ])assert.notEqual((await handler.fetch(rq,environment)).status,200);
    assert.equal(s.calls(),0);
    let bad=await configure(s.env,{...rawBinding,expires_at_ms:now-1});assert.notEqual((await handler.fetch(request(bad),s.env)).status,200);
    bad=await configure(s.env,{...rawBinding,expires_at_ms:now+300001});assert.notEqual((await handler.fetch(request(bad),s.env)).status,200);
    bad=await configure(s.env,{...rawBinding,prompt_sha256:h("wrong prompt")});assert.notEqual((await handler.fetch(request(bad),s.env)).status,200);
    await configure(s.env);assert.equal(s.calls(),0);
    // A valid signature alone can never change the admin proof route.
    assert.equal((await s.q.fetch(new Request("https://quota.internal/proof",{method:"POST",headers:{"x-vietlaw-one-shot-signature":sig},body:"{}"}))).status,403);
    const response=await handler.fetch(request(sig),s.env);assert.equal(response.status,200);
    const result=await response.json();assert.equal(result.status,"DraftUnverified");assert.equal(result.provider_receipt_id,item.prompt_sha256);
    assert.equal(s.calls(),1);
    const budget=s.db.prepare("SELECT proof_ms,consumed_highwater,reserved FROM day_budget").get();
    assert.equal(budget.proof_ms,-1);assert.equal(budget.consumed_highwater,0);assert.equal(budget.reserved,160);
    assert.equal(s.db.prepare("SELECT count(*) AS n FROM one_shot_claim").get().n,1);
    s.restart();const replay=await handler.fetch(request(sig),s.env);assert.equal(replay.status,503);
    assert.deepEqual(await replay.json(),{status:"Deferred",one_shot_id:rawBinding.one_shot_id,binding_sha256:s.env.ONE_SHOT_BINDING_SHA256,stage:"RESERVATION_UNCONFIRMED"});
    assert.equal(s.calls(),1);
    const newSig=await configure(s.env,{...rawBinding,one_shot_id:h("new shot")});assert.notEqual((await handler.fetch(request(newSig),s.env)).status,200);assert.equal(s.calls(),1);
    // An already dispatched response arriving after expiry cannot publish a draft.
    const late=setup(),lateSig=await configure(late.env);
    const originalRun=late.env.AI.run;
    late.env.AI.run=async(...args)=>{const value=await originalRun(...args);Date.now=()=>rawBinding.expires_at_ms;return value;};
    assert.notEqual((await handler.fetch(request(lateSig),late.env)).status,200);
    Date.now=()=>now;assert.equal(late.calls(),1);
    assert.equal(late.db.prepare("SELECT outcome FROM reservation").get().outcome,"uncertain");
    // The diagnostic belongs to this successfully authenticated request only.
    const pre=setup(),preSig=await configure(pre.env);
    const preResponse=await handler.fetch(request(preSig),{...pre.env,AI:undefined});
    assert.equal(preResponse.status,503);assert.equal((await preResponse.json()).stage,"BEFORE_RESERVATION");
    assert.equal(pre.calls(),0);assert.equal(pre.db.prepare("SELECT count(*) AS n FROM one_shot_claim").get().n,0);
    const badResponse=await handler.fetch(request(b64(new Uint8Array(64))),pre.env);
    assert.equal(badResponse.status,401);assert.deepEqual(await badResponse.json(),{status:"Unauthorized"});
    const malformed=setup(),malSig=await configure(malformed.env);
    malformed.env.QUOTA.get=()=>({async fetch(){return new Response("!",{status:200});}});
    const malformedResponse=await handler.fetch(request(malSig),malformed.env);
    assert.equal(malformedResponse.status,503);assert.equal((await malformedResponse.json()).stage,"RESERVATION_UNCONFIRMED");
    assert.equal(malformed.calls(),0);
    const fail=setup(),failSig=await configure(fail.env);
    const run=fail.env.AI.run;fail.env.AI.run=async (...args)=>{await run(...args);throw Error("SECRET_PROVIDER_ERROR");};
    const failed=await handler.fetch(request(failSig),fail.env);
    assert.equal(failed.status,503);const failedBody=await failed.text();assert.equal(JSON.parse(failedBody).stage,"AI_OR_RESULT_UNCONFIRMED");assert.ok(!failedBody.includes("SECRET_PROVIDER_ERROR"));
    assert.equal(fail.calls(),1);assert.equal(fail.db.prepare("SELECT reserved FROM day_budget").get().reserved,160);
    const finishFail=setup(),finishSig=await configure(finishFail.env);
    finishFail.env.QUOTA.get=()=>({async fetch(req){return new URL(req.url).pathname==="/finish"?new Response(null,{status:503}):finishFail.q.fetch(req);}});
    const unfinished=await handler.fetch(request(finishSig),finishFail.env);
    assert.equal(unfinished.status,503);assert.equal((await unfinished.json()).stage,"FINISH_UNCONFIRMED");assert.equal(finishFail.calls(),1);
    // Existing ordinary numeric-proof route stays fail-closed with unknown usage.
    const ordinary=setup();delete ordinary.env.ONE_SHOT_MODE;ordinary.env.ENABLE_INFERENCE="true";ordinary.env.ACCOUNT_PLAN_VERIFIED="FREE";
    const ordinaryResponse=await handler.fetch(request(null,undefined,"/summarize",ordinary.env.INTERNAL_BEARER_SECRET),ordinary.env);assert.equal(ordinaryResponse.status,503);assert.deepEqual(await ordinaryResponse.json(),{status:"Deferred"});
    assert.equal(ordinary.calls(),0);
    // Any known account-wide proof still imposes the unchanged headroom guard.
    const high=setup(),highSig=await configure(high.env);
    high.env.ACCOUNT_FREE_PROOF_JSON=JSON.stringify({day:new Date(now).toISOString().slice(0,10),checked_at:new Date(now).toISOString(),plan:"free",model:MODEL,
      consumed_neurons:8900,account_plan_verified_free:true,model_available:true});
    assert.notEqual((await handler.fetch(request(highSig),high.env)).status,200);assert.equal(high.calls(),0);
    assert.equal(high.db.prepare("SELECT count(*) AS n FROM one_shot_claim").get().n,1);
    delete high.env.ACCOUNT_FREE_PROOF_JSON;assert.notEqual((await handler.fetch(request(highSig),high.env)).status,200);assert.equal(high.calls(),0); const reissued=await configure(high.env,{...rawBinding,one_shot_id:h("guard denied reissue")});assert.notEqual((await handler.fetch(request(reissued),high.env)).status,200);assert.equal(high.calls(),0);assert.equal(high.db.prepare("SELECT count(*) AS n FROM one_shot_claim").get().n,1);
  } finally{Date.now=old;dbs.forEach(db=>db.close());}
});
