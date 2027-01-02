import test from "node:test";
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {DatabaseSync} from "node:sqlite";
import {createHandler,MODEL} from "../src/index.js";
import {Quota} from "../src/quota.js";
import {signedFreePlanMessage} from "../src/free-provider-hard-stop.js";
import {NORMAL_TRIAL_MODE,TRIAL_ACCOUNT,TRIAL_WORKER} from "../src/normal-free-trial.js";
import {NORMAL_TRIAL_ADMITTED,TRIAL_SOURCE,TRIAL_PROMPT,TRIAL_VERSION,TRIAL_ANCHOR,TRIAL_POLICY,TRIAL_MANIFEST} from "../src/normal-trial-admitted.js";

test("reviewed ND466 normal mode remains off by default, then synthetic exact ADMIN+INTERNAL+DO path commits once",async()=>{
  const db=new DatabaseSync(":memory:");
  const sql={exec(q,...args){const st=db.prepare(q), rows=/^\s*SELECT/i.test(q)?st.all(...args):(st.run(...args),[]);return{toArray:()=>rows};}};
  const storage={sql,transactionSync(f){db.exec("BEGIN");try{const v=f();db.exec("COMMIT");return v;}catch(e){db.exec("ROLLBACK");throw e;}}};
  const now=Date.now(),day=new Date(now).toISOString().slice(0,10);
  const H=v=>createHash("sha256").update(v).digest("hex");
  const signer=await crypto.subtle.generateKey({name:"ECDSA",namedCurve:"P-256"},true,["sign","verify"]);
  const publicJwk=await crypto.subtle.exportKey("jwk",signer.publicKey);
  const jwk={kty:publicJwk.kty,crv:publicJwk.crv,x:publicJwk.x,y:publicJwk.y};
  const release="a".repeat(64),deployment="11111111-1111-1111-1111-111111111111",
    serving="22222222-2222-2222-2222-222222222222";
  const c={schema:1,reviewed:true,account_sha256:TRIAL_ACCOUNT,worker:TRIAL_WORKER,model:MODEL,
    policy_sha256:TRIAL_POLICY,candidate_manifest_sha256:TRIAL_MANIFEST,worker_release_sha256:release,
    source_sha256:TRIAL_SOURCE,prompt_sha256:TRIAL_PROMPT,document_version_sha256:TRIAL_VERSION,
    admin_public_jwk:jwk,admin_public_jwk_sha256:H(JSON.stringify(jwk))};
  const control=JSON.stringify(c);
  const receipt={schema:"FreeProviderHardStopV1",role:"ADMIN",account_sha256:TRIAL_ACCOUNT,
    plan:"free",model:MODEL,worker:TRIAL_WORKER,worker_deployment_id:deployment,worker_version_id:serving,
    worker_release_sha256:release,policy_sha256:TRIAL_POLICY,candidate_manifest_sha256:TRIAL_MANIFEST,
    document_version_sha256:TRIAL_VERSION,source_sha256:TRIAL_SOURCE,prompt_sha256:TRIAL_PROMPT,
    plan_evidence_sha256:"9".repeat(64),provider_daily_cap_neurons:10000,meter_state:"unavailable",
    shared_headroom_verified:false,native_free_hard_stop_attested:true,native_binding_only_attested:true,
    model_free_available_attested:true,paid_path_absent_attested:true,utc_day:day,
    plan_observed_at_ms:now-500,issued_at_ms:now-250,expires_at_ms:now+120000};
  const raw=JSON.stringify(receipt);
  const sig=Buffer.from(await crypto.subtle.sign({name:"ECDSA",hash:"SHA-256"},signer.privateKey,
    new TextEncoder().encode(signedFreePlanMessage(raw)))).toString("base64url");
  const body=JSON.stringify({source_sha256:TRIAL_SOURCE,receipt_raw:raw,receipt_signature:sig});
  let calls=0;
  const env={ENABLE_INFERENCE:"false",ACCOUNT_PLAN_VERIFIED:"UNVERIFIED",
    ADMIN_BEARER_SECRET:"a".repeat(43),INTERNAL_BEARER_SECRET:"i".repeat(43),
    CF_VERSION_METADATA:{id:serving},NORMAL_FREE_TRIAL_CONTROL_JSON:control,NORMAL_FREE_TRIAL_CONTROL_SHA256:H(control),
    AI:{async run(model,args){calls++;assert.equal(model,MODEL);assert.equal(H(args.prompt),TRIAL_PROMPT);
      assert.deepEqual(Object.keys(args).sort(),["max_tokens","prompt","raw","stream","temperature"]);
      assert.equal(args.raw,true);assert.equal(args.stream,false);assert.equal(args.max_tokens,500);
      return {object:"chat.completion",choices:[{finish_reason:"stop",message:{role:"assistant",content:JSON.stringify({bullets:[{
        text:"Điều khoản quy định ngày hiệu lực của nghị định.",anchor:TRIAL_ANCHOR,
        exact_supporting_quote:NORMAL_TRIAL_ADMITTED[TRIAL_SOURCE].text
      }]})}}],usage:{prompt_tokens:215,completion_tokens:50}};}}};
  const q=new Quota({storage,blockConcurrencyWhile:f=>f()},env);
  env.QUOTA={get:()=>q,idFromName:()=>1};
  sql.exec("INSERT INTO one_shot_claim(id,binding_sha256,claimed_ms) VALUES(?,?,?)","1".repeat(64),"2".repeat(64),now-86400000);
  const call=(value=body,auth=env.INTERNAL_BEARER_SECRET)=>createHandler().fetch(new Request("https://example.invalid/summarize",{
    method:"POST",headers:{"content-type":"application/json","authorization":"Bearer "+auth},body:value}),env);
  assert.equal((await call()).status,503);assert.equal(calls,0);
  env.NORMAL_FREE_TRIAL_MODE=NORMAL_TRIAL_MODE;
  assert.equal((await call(body,env.ADMIN_BEARER_SECRET)).status,401);
  env.CF_VERSION_METADATA.id="33333333-3333-3333-3333-333333333333";
  assert.equal((await call()).status,503);env.CF_VERSION_METADATA.id=serving;
  assert.equal(calls,0);assert.equal(db.prepare("SELECT COUNT(*) AS n FROM reservation").get().n,0);
  const response=await call();assert.equal(response.status,200);
  const v=await response.json();
  assert.equal(v.status,"DraftUnverified");assert.equal(v.document_version_sha256,TRIAL_VERSION);
  assert.equal(v.anchor,TRIAL_ANCHOR);assert.equal(v.plan_receipt_sha256,H(raw));
  assert.equal(v.worker_version_id,serving);assert.equal(v.reserved_project_neurons,160);
  assert.equal(calls,1);
  assert.equal(db.prepare("SELECT outcome FROM reservation WHERE id=?").get(TRIAL_PROMPT).outcome,"success");
  assert.equal(db.prepare("SELECT reserved FROM day_budget WHERE day=?").get(day).reserved,160);
  assert.equal(db.prepare("SELECT id FROM one_shot_claim").get().id,"1".repeat(64));
  assert.equal((await call()).status,503);assert.equal(calls,1);
  db.close();
});
