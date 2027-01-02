import test from "node:test";
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {chmod,mkdtemp,readFile,rm,readdir} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {dispatchReviewedNormalTrial} from "./normal-free-trial-controller.mjs";
import {normalJournalBindingSha256} from "./normal-free-caller-journal.mjs";
import {signedFreePlanMessage} from "../src/free-provider-hard-stop.js";
import {NORMAL_TRIAL_MODE,TRIAL_ACCOUNT,TRIAL_MODEL,TRIAL_WORKER} from "../src/normal-free-trial.js";
import {TRIAL_POLICY,TRIAL_MANIFEST,TRIAL_SOURCE,TRIAL_VERSION,TRIAL_PROMPT,TRIAL_ANCHOR,NORMAL_TRIAL_ADMITTED} from "../src/normal-trial-admitted.js";

test("normal controller validates exact release and one synthetic native receipt with private journal",async t=>{
  // Exact nonsecret provider resource IDs supplied by the authorized test
  // environment; no account identifiers/credentials written to fixture source.
  const accountId=process.env.VIETLAW_TEST_CT_ACCOUNT_ID,namespaceId=process.env.VIETLAW_TEST_CT_NAMESPACE_ID;
  if(!accountId||!namespaceId){t.skip("exact scoped metadata fixture inputs not supplied");return;}
  const H=v=>createHash("sha256").update(v).digest("hex");
  assert.equal(H("cf-account:"+accountId),TRIAL_ACCOUNT);
  const names=["admitted.js","free-provider-hard-stop.js","free-provider-reservation-candidate.js","index.js",
    "normal-free-trial.js","normal-trial-admitted.js","one-shot.js","quota.js","receipt-read.js"];
  const modules=[];let manifest="";
  for(const name of names){const bytes=await readFile(new URL("../src/"+name,import.meta.url));
    modules.push({name,content_type:"application/javascript+module",content_base64:bytes.toString("base64")});
    manifest+=name+" "+bytes.length+" "+H(bytes)+"\n";}
  const release=H(manifest),serving="11111111-1111-1111-1111-111111111111",deployment="22222222-2222-2222-2222-222222222222";
  const now=Date.now(),day=new Date(now).toISOString().slice(0,10);
  const key=await crypto.subtle.generateKey({name:"ECDSA",namedCurve:"P-256"},true,["sign","verify"]);
  const pub=await crypto.subtle.exportKey("jwk",key.publicKey),jwk={kty:pub.kty,crv:pub.crv,x:pub.x,y:pub.y};
  const controlRaw=JSON.stringify({schema:1,reviewed:true,account_sha256:TRIAL_ACCOUNT,worker:TRIAL_WORKER,model:TRIAL_MODEL,
    policy_sha256:TRIAL_POLICY,candidate_manifest_sha256:TRIAL_MANIFEST,worker_release_sha256:release,
    source_sha256:TRIAL_SOURCE,prompt_sha256:TRIAL_PROMPT,document_version_sha256:TRIAL_VERSION,
    admin_public_jwk:jwk,admin_public_jwk_sha256:H(JSON.stringify(jwk))});
  const plan={schema:"FreeProviderHardStopV1",role:"ADMIN",account_sha256:TRIAL_ACCOUNT,plan:"free",
    model:TRIAL_MODEL,worker:TRIAL_WORKER,worker_deployment_id:deployment,worker_version_id:serving,
    worker_release_sha256:release,policy_sha256:TRIAL_POLICY,candidate_manifest_sha256:TRIAL_MANIFEST,
    document_version_sha256:TRIAL_VERSION,source_sha256:TRIAL_SOURCE,prompt_sha256:TRIAL_PROMPT,
    plan_evidence_sha256:"9".repeat(64),provider_daily_cap_neurons:10000,meter_state:"unavailable",
    shared_headroom_verified:false,native_free_hard_stop_attested:true,native_binding_only_attested:true,
    model_free_available_attested:true,paid_path_absent_attested:true,utc_day:day,plan_observed_at_ms:now-500,
    issued_at_ms:now-250,expires_at_ms:now+120000};
  const planReceiptRaw=JSON.stringify(plan),planReceiptSignature=Buffer.from(await crypto.subtle.sign(
    {name:"ECDSA",hash:"SHA-256"},key.privateKey,new TextEncoder().encode(signedFreePlanMessage(planReceiptRaw)))).toString("base64url");
  const binding={schema:"NormalFreeCallerJournalV1",policy:"FreeProviderHardStopV1",attempt_id:TRIAL_PROMPT,
    account_sha256:TRIAL_ACCOUNT,worker:TRIAL_WORKER,model:TRIAL_MODEL,worker_release_sha256:release,
    worker_version_id:serving,worker_deployment_id:deployment,policy_sha256:TRIAL_POLICY,
    candidate_manifest_sha256:TRIAL_MANIFEST,document_version_sha256:TRIAL_VERSION,source_sha256:TRIAL_SOURCE,
    prompt_sha256:TRIAL_PROMPT,anchor:TRIAL_ANCHOR,prompt_token_bound:888,plan_receipt_sha256:H(planReceiptRaw),
    plan_observed_at_ms:plan.plan_observed_at_ms,expires_at_ms:plan.expires_at_ms};
  const draft={bullets:[{text:"Thời điểm hiệu lực được quy định tại điều khoản.",anchor:TRIAL_ANCHOR,
    exact_supporting_quote:NORMAL_TRIAL_ADMITTED[TRIAL_SOURCE].text}]};
  const response={status:"DraftUnverified",source_sha256:TRIAL_SOURCE,prompt_sha256:TRIAL_PROMPT,
    document_version_sha256:TRIAL_VERSION,anchor:TRIAL_ANCHOR,model:TRIAL_MODEL,provider_receipt_id:TRIAL_PROMPT,
    reservation_id:TRIAL_PROMPT,reserved_project_neurons:160,policy_sha256:TRIAL_POLICY,candidate_manifest_sha256:TRIAL_MANIFEST,
    worker_release_sha256:release,worker_version_id:serving,worker_deployment_id:deployment,plan_receipt_sha256:H(planReceiptRaw),
    draft,usage:{prompt_tokens:215,completion_tokens:50}};
  const bindings=[{name:"AI",type:"ai"},{name:"QUOTA",type:"durable_object_namespace",class_name:"Quota",namespace_id:namespaceId},
    {name:"ADMIN_BEARER_SECRET",type:"secret_text"},{name:"INTERNAL_BEARER_SECRET",type:"secret_text"},
    {name:"ENABLE_INFERENCE",type:"plain_text",text:"false"},{name:"ACCOUNT_PLAN_VERIFIED",type:"plain_text",text:"UNVERIFIED"},
    {name:"NORMAL_FREE_TRIAL_MODE",type:"plain_text",text:NORMAL_TRIAL_MODE},
    {name:"NORMAL_FREE_TRIAL_CONTROL_JSON",type:"plain_text",text:controlRaw},
    {name:"NORMAL_FREE_TRIAL_CONTROL_SHA256",type:"plain_text",text:H(controlRaw)},{name:"CF_VERSION_METADATA",type:"version_metadata"}];
  let posts=0; const root="https://api.cloudflare.com/client/v4/accounts/"+accountId+"/workers/";
  const json=(url,body)=>{const r=new Response(JSON.stringify(body),{status:200,headers:{"content-type":"application/json"}});Object.defineProperty(r,"url",{value:url});return r;};
  const fetcher=async(url,opt)=>{
    if(url===root+"scripts/"+TRIAL_WORKER+"/deployments"&&opt.method==="GET")
      return json(url,{success:true,result:{deployments:[{id:deployment,versions:[{version_id:serving,percentage:100}]}]}});
    if(url===root+"workers/"+TRIAL_WORKER+"/versions/"+serving+"?include=modules"&&opt.method==="GET")
      return json(url,{success:true,result:{id:serving,bindings,modules,usage_model:"standard",compatibility_date:"2026-12-30",main_module:"index.js",migration_tag:"v1"}});
    assert.equal(url,"https://vietlawopen-summary.cthungdiep.workers.dev/summarize");assert.equal(opt.method,"POST");
    assert.equal(opt.redirect,"error");assert.deepEqual(JSON.parse(opt.body),{source_sha256:TRIAL_SOURCE,receipt_raw:planReceiptRaw,receipt_signature:planReceiptSignature});
    posts++;return json(url,response);
  };
  const dir=await mkdtemp(join(tmpdir(),"vietlaw-reviewed-normal-trial-"));if(process.platform!=="win32")await chmod(dir,0o700);
  try{
    const args={mode:"AUTHORIZED_ND466_NORMAL_TRIAL_V1",directory:dir,binding,
      expectedBindingSha256:normalJournalBindingSha256(binding),approvedPolicySha256:TRIAL_POLICY,
      accountId,scopedApiToken:"synthetic-metadata-token",internalSecret:"i".repeat(43),
      controlRaw,planReceiptRaw,planReceiptSignature,fetcher};
    await assert.rejects(dispatchReviewedNormalTrial({...args,mode:undefined}),/NORMAL_CONTROLLER_OFF/);
    assert.equal(posts,0);assert.deepEqual(await readdir(dir),[]);
    const final=await dispatchReviewedNormalTrial(args);
    assert.equal(final.phase,"RECEIPT_VALIDATED");assert.equal(final.dispatch_authorized,false);assert.equal(posts,1);
    assert.equal(final.draft_sha256,H(JSON.stringify(draft)));
    const lines=(await readFile(join(dir,TRIAL_PROMPT+".jsonl"),"utf8")).trim().split("\n").map(JSON.parse);
    assert.deepEqual(lines.map(x=>x.phase),["READY","REQUEST_STARTED","RECEIPT_VALIDATED"]);
    assert.equal(H(await readFile(join(dir,TRIAL_PROMPT+".private-draft.json"))),final.draft_sha256);
    assert.ok(!JSON.stringify(lines).includes(draft.bullets[0].exact_supporting_quote));
    await assert.rejects(dispatchReviewedNormalTrial(args),/NORMAL_CONTROLLER_HOLD_NO_RETRY/);assert.equal(posts,1);
  }finally{await rm(dir,{recursive:true,force:true});}
});
