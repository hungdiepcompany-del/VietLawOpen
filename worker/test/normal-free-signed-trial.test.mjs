import test from "node:test";
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {DatabaseSync} from "node:sqlite";
import {mkdtemp,readFile,rm,chmod,readdir} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {createHandler,MODEL} from "../src/index.js";
import {Quota} from "../src/quota.js";
import {signedFreePlanMessage} from "../src/free-provider-hard-stop.js";
import {SIGNED_NORMAL_TRIAL_MODE,TRIAL_ACCOUNT,TRIAL_WORKER,TRIAL_ORIGIN,signedNormalBindingManifestSha256,
  loadSignedNormalAuthority,signedNormalInternalMessage} from "../src/normal-free-trial.js";
import {NORMAL_TRIAL_ADMITTED,TRIAL_SOURCE,TRIAL_PROMPT,TRIAL_VERSION,TRIAL_ANCHOR,TRIAL_POLICY,TRIAL_MANIFEST,TRIAL_PROMPT_BOUND} from "../src/normal-trial-admitted.js";
import {dispatchReviewedSignedNormalTrial} from "../tools/normal-free-trial-controller.mjs";
import {normalJournalBindingSha256} from "../tools/normal-free-caller-journal.mjs";
test("NQ54 signed-only roles gate Worker, private DO and sole journaled mock dispatch; old modes retired",async()=>{
  const db=new DatabaseSync(":memory:");
  const sql={exec(q,...args){const st=db.prepare(q),rows=/^\s*SELECT/i.test(q)?st.all(...args):(st.run(...args),[]);return {toArray:()=>rows};}};
  const storage={sql,transactionSync(f){db.exec("BEGIN");try{const v=f();db.exec("COMMIT");return v;}catch(e){db.exec("ROLLBACK");throw e;}}};
  const now=Date.now(),day=new Date(now).toISOString().slice(0,10),H=v=>createHash("sha256").update(v).digest("hex");
  const admin=await crypto.subtle.generateKey({name:"ECDSA",namedCurve:"P-256"},false,["sign","verify"]);
  const internal=await crypto.subtle.generateKey({name:"ECDSA",namedCurve:"P-256"},false,["sign","verify"]);
  const pub=async key=>{const j=await crypto.subtle.exportKey("jwk",key.publicKey);return {kty:j.kty,crv:j.crv,x:j.x,y:j.y};};
  const adminJwk=await pub(admin),internalJwk=await pub(internal);
  const release="a".repeat(64),deployment="11111111-1111-1111-1111-111111111111",version="22222222-2222-2222-2222-222222222222";
  const c={schema:1,reviewed:true,account_sha256:TRIAL_ACCOUNT,worker:TRIAL_WORKER,model:MODEL,
    policy_sha256:TRIAL_POLICY,candidate_manifest_sha256:TRIAL_MANIFEST,worker_release_sha256:release,source_sha256:TRIAL_SOURCE,
    prompt_sha256:TRIAL_PROMPT,document_version_sha256:TRIAL_VERSION,admin_public_jwk:adminJwk,admin_public_jwk_sha256:H(JSON.stringify(adminJwk)),
    internal_public_jwk:internalJwk,internal_public_jwk_sha256:H(JSON.stringify(internalJwk))};
  const controlRaw=JSON.stringify(c),controlPin=H(controlRaw);
  const readback={schema:"VietLawOpen/ConnectorReadbackV1",account_sha256:TRIAL_ACCOUNT,worker:TRIAL_WORKER,model:MODEL,
    worker_deployment_id:deployment,worker_version_id:version,worker_release_sha256:release,control_sha256:controlPin,
    traffic_percent:100,module_count:9,module_manifest_sha256:release,binding_count:10,
    binding_manifest_sha256:await signedNormalBindingManifestSha256(controlPin),usage_model:"standard",
    compatibility_date:"2026-12-30",main_module:"index.js",compatibility_flag_count:0,mode:SIGNED_NORMAL_TRIAL_MODE,
    legacy_enable_inference:"false",legacy_account_plan:"UNVERIFIED",native_binding_only:true,
    quota_namespace_sha256:"11259857f451406490e5561fd50e1662ea170dcfce5a73cc2cd407ea0853cbed",migration_tag:"v1",observed_at_ms:now-750};
  const connectorReadbackRaw=JSON.stringify(readback);
  const plan={schema:"FreeProviderHardStopV1",role:"ADMIN",account_sha256:TRIAL_ACCOUNT,plan:"free",model:MODEL,worker:TRIAL_WORKER,
    worker_deployment_id:deployment,worker_version_id:version,worker_release_sha256:release,policy_sha256:TRIAL_POLICY,
    candidate_manifest_sha256:TRIAL_MANIFEST,document_version_sha256:TRIAL_VERSION,source_sha256:TRIAL_SOURCE,prompt_sha256:TRIAL_PROMPT,
    plan_evidence_sha256:H(connectorReadbackRaw),provider_daily_cap_neurons:10000,meter_state:"unavailable",
    shared_headroom_verified:false,native_free_hard_stop_attested:true,native_binding_only_attested:true,model_free_available_attested:true,
    paid_path_absent_attested:true,utc_day:day,plan_observed_at_ms:now-500,issued_at_ms:now-250,expires_at_ms:now+110000};
  const planReceiptRaw=JSON.stringify(plan);
  const sign=async(key,message)=>Buffer.from(await crypto.subtle.sign({name:"ECDSA",hash:"SHA-256"},key,new TextEncoder().encode(message))).toString("base64url");
  const planReceiptSignature=await sign(admin.privateKey,signedFreePlanMessage(planReceiptRaw));
  const request={source_sha256:TRIAL_SOURCE,receipt_raw:planReceiptRaw,receipt_signature:planReceiptSignature,connector_readback_raw:connectorReadbackRaw};
  const extended=JSON.stringify({...plan,expires_at_ms:readback.observed_at_ms+120001});
  const extendedSig=await sign(admin.privateKey,signedFreePlanMessage(extended));
  assert.equal(await loadSignedNormalAuthority(controlRaw,controlPin,version,{...request,receipt_raw:extended,receipt_signature:extendedSig},Date.now()),null);
  const scope=await loadSignedNormalAuthority(controlRaw,controlPin,version,request,Date.now());assert.ok(scope);
  const signed={...request,internal_signature:await sign(internal.privateKey,signedNormalInternalMessage(scope,request))};
  const roleSwap={...request,internal_signature:await sign(admin.privateKey,signedNormalInternalMessage(scope,request))};
  let calls=0,posts=0,writes=0,captured;
  const env={ENABLE_INFERENCE:"false",ACCOUNT_PLAN_VERIFIED:"UNVERIFIED",ADMIN_BEARER_SECRET:"a".repeat(43),INTERNAL_BEARER_SECRET:"i".repeat(43),
    CF_VERSION_METADATA:{id:version},NORMAL_FREE_TRIAL_CONTROL_JSON:controlRaw,NORMAL_FREE_TRIAL_CONTROL_SHA256:controlPin,
    AI:{async run(model,args){calls++;assert.equal(model,MODEL);assert.equal(H(args.prompt),TRIAL_PROMPT);
      return {object:"chat.completion",choices:[{finish_reason:"stop",message:{role:"assistant",content:JSON.stringify({bullets:[
        {text:"Synthetic draft",anchor:TRIAL_ANCHOR,exact_supporting_quote:NORMAL_TRIAL_ADMITTED[TRIAL_SOURCE].text}]})}}],usage:{prompt_tokens:304,completion_tokens:50}};}}};
  const q=new Quota({storage,blockConcurrencyWhile:f=>f()},env);env.QUOTA={idFromName:()=>1,get:()=>({fetch:async(req)=>{writes++;assert.equal(req.headers.get("authorization"),"Bearer "+env.INTERNAL_BEARER_SECRET);return q.fetch(req);}})};
  sql.exec("INSERT INTO one_shot_claim(id,binding_sha256,claimed_ms) VALUES(?,?,?)","1".repeat(64),"2".repeat(64),now-86400000);
  const call=(body,auth,url=TRIAL_ORIGIN+"/summarize")=>createHandler().fetch(new Request(url,{method:"POST",
    headers:{"content-type":"application/json",...(auth?{authorization:"Bearer "+auth}:{})},body:JSON.stringify(body)}),env);
  const b={schema:"NormalFreeCallerJournalV1",policy:"FreeProviderHardStopV1",attempt_id:TRIAL_PROMPT,account_sha256:TRIAL_ACCOUNT,
    worker:TRIAL_WORKER,model:MODEL,worker_release_sha256:release,worker_version_id:version,worker_deployment_id:deployment,
    policy_sha256:TRIAL_POLICY,candidate_manifest_sha256:TRIAL_MANIFEST,document_version_sha256:TRIAL_VERSION,source_sha256:TRIAL_SOURCE,
    prompt_sha256:TRIAL_PROMPT,anchor:TRIAL_ANCHOR,prompt_token_bound:TRIAL_PROMPT_BOUND,plan_receipt_sha256:H(planReceiptRaw),
    plan_observed_at_ms:plan.plan_observed_at_ms,expires_at_ms:plan.expires_at_ms};
  const dir=await mkdtemp(join(tmpdir(),"vietlaw-signed-private-mock-"));if(process.platform!=="win32")await chmod(dir,0o700);
  try{
    assert.equal((await call(signed)).status,401); // mode absent, legacy auth rejects
    for(const oldMode of ["ND466_NORMAL_FREE_TRIAL_V1","ND466_NORMAL_FREE_SIGNED_TRIAL_V1"]){
      env.NORMAL_FREE_TRIAL_MODE=oldMode;const old=await call(signed);
      assert.equal(old.status,503);assert.equal(old.headers.get("x-vietlaw-trial-stage"),null);
    }
    assert.throws(()=>normalJournalBindingSha256({...b,source_sha256:"b4a7e97755b4b0beb449a2cc34894c686044ba5ec8f6d334aefbf6ffd8eea421"}),/NORMAL_JOURNAL_BINDING_INVALID/);
    env.NORMAL_FREE_TRIAL_MODE=SIGNED_NORMAL_TRIAL_MODE;
    assert.equal((await call(signed,env.INTERNAL_BEARER_SECRET)).status,401);
    assert.equal((await call(signed,undefined,"https://example.invalid/summarize")).status,401);
    const deniedRole=await call(roleSwap);assert.equal(deniedRole.status,503);assert.equal(deniedRole.headers.get("x-vietlaw-trial-stage"),null);
    assert.equal((await call({...signed,connector_readback_raw:JSON.stringify({...readback,traffic_percent:99})})).status,503);
    env.CF_VERSION_METADATA.id="33333333-3333-3333-3333-333333333333";
    assert.equal((await call(signed)).status,503);env.CF_VERSION_METADATA.id=version;
    const direct=await q.fetch(new Request("https://quota.internal/reserve-normal-free-trial",{method:"POST",
      headers:{"content-type":"application/json",authorization:"Bearer "+env.INTERNAL_BEARER_SECRET},body:JSON.stringify(roleSwap)}));
    assert.equal(direct.status,403);assert.equal(calls,0);assert.equal(writes,0);assert.equal(db.prepare("SELECT COUNT(*) AS n FROM reservation").get().n,0);
    const fetcher=async(url,opt)=>{
      assert.equal(url,TRIAL_ORIGIN+"/summarize");assert.equal(opt.method,"POST");assert.equal(opt.redirect,"error");
      assert.deepEqual(opt.headers,{"content-type":"application/json"});posts++;captured=JSON.parse(opt.body);
      const r=await createHandler().fetch(new Request(url,{method:opt.method,headers:opt.headers,body:opt.body}),env);
      Object.defineProperty(r,"url",{value:url});return r;
    };
    const args={directory:dir,binding:b,expectedBindingSha256:normalJournalBindingSha256(b),approvedPolicySha256:TRIAL_POLICY,
      controlRaw,expectedControlSha256:controlPin,planReceiptRaw,planReceiptSignature,connectorReadbackRaw,internalPrivateKey:internal.privateKey,fetcher};
    await assert.rejects(dispatchReviewedSignedNormalTrial(args),/SIGNED_CONTROLLER_OFF/);assert.deepEqual(await readdir(dir),[]);
    const result=await dispatchReviewedSignedNormalTrial({...args,mode:"AUTHORIZED_NQ54_SIGNED_NORMAL_TRIAL_V1"});
    assert.equal(result.phase,"RECEIPT_VALIDATED");assert.equal(result.status,"DraftUnverified");assert.equal(posts,1);assert.equal(calls,1);
    assert.equal(db.prepare("SELECT outcome FROM reservation WHERE id=?").get(TRIAL_PROMPT).outcome,"success");
    assert.equal(db.prepare("SELECT reserved FROM day_budget WHERE day=?").get(day).reserved,160);
    assert.equal(db.prepare("SELECT id FROM one_shot_claim").get().id,"1".repeat(64));
    const rows=(await readFile(join(dir,TRIAL_PROMPT+".jsonl"),"utf8")).trim().split("\n").map(JSON.parse);
    assert.deepEqual(rows.map(x=>x.phase),["READY","REQUEST_STARTED","RECEIPT_VALIDATED"]);
    assert.ok(!JSON.stringify(rows).includes(env.INTERNAL_BEARER_SECRET)&&!JSON.stringify(rows).includes(planReceiptSignature));
    const duplicate=await call(captured);assert.equal(duplicate.status,503);assert.equal(duplicate.headers.get("x-vietlaw-trial-stage"),"RESERVATION_UNCONFIRMED");assert.equal(calls,1);
    await assert.rejects(dispatchReviewedSignedNormalTrial({...args,mode:"AUTHORIZED_NQ54_SIGNED_NORMAL_TRIAL_V1"}),/SIGNED_CONTROLLER_HOLD_NO_RETRY/);assert.equal(posts,1);
    // Synthetic transport-only fixture; separate scratch journal, never calls real endpoint/DO/AI.
    const httpDir=await mkdtemp(join(tmpdir(),"vietlaw-signed-http-mock-"));
    try{if(process.platform!=="win32")await chmod(httpDir,0o700);let failedPosts=0;
      const denied=async(url)=>{failedPosts++;const r=new Response("UNTRUSTED_PROVIDER_BODY",{status:503,headers:{"x-vietlaw-trial-stage":"PROVIDER_AUTH_HOLD"}});Object.defineProperty(r,"url",{value:url});return r;};
      const deniedArgs={...args,directory:httpDir,mode:"AUTHORIZED_NQ54_SIGNED_NORMAL_TRIAL_V1",fetcher:denied};
      await assert.rejects(dispatchReviewedSignedNormalTrial(deniedArgs),/SIGNED_CONTROLLER_HOLD_NO_RETRY/);
      const failedRaw=await readFile(join(httpDir,TRIAL_PROMPT+".jsonl"),"utf8"),failed=failedRaw.trim().split("\n").map(JSON.parse);
      assert.deepEqual(failed.map(x=>x.phase),["READY","REQUEST_STARTED","UNCERTAIN"]);
      assert.equal(failed[2].transport_class,"HTTP_NON_SUCCESS");assert.equal(failed[2].http_status,503);assert.equal(failed[2].authenticated_stage,"PROVIDER_AUTH_HOLD");
      assert.ok(!failedRaw.includes("UNTRUSTED_PROVIDER_BODY")&&!failedRaw.includes(planReceiptSignature));
      await assert.rejects(dispatchReviewedSignedNormalTrial(deniedArgs),/SIGNED_CONTROLLER_HOLD_NO_RETRY/);assert.equal(failedPosts,1);
    }finally{await rm(httpDir,{recursive:true,force:true});}
  }finally{await rm(dir,{recursive:true,force:true});db.close();}
});
