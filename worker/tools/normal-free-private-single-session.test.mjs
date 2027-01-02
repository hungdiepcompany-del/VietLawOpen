import test from "node:test";
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {execFileSync} from "node:child_process";
import {mkdtemp,copyFile,writeFile,readFile,rm,chmod,rename} from "node:fs/promises";
import {join} from "node:path";
import {runPrivateSingleSession} from "./normal-free-private-single-session.mjs";
import {normalJournalBindingSha256} from "./normal-free-caller-journal.mjs";
import {signedFreePlanMessage} from "../src/free-provider-hard-stop.js";
import {TRIAL_ACCOUNT,TRIAL_MODEL,TRIAL_WORKER,NORMAL_TRIAL_MODE} from "../src/normal-free-trial.js";
import {TRIAL_POLICY,TRIAL_MANIFEST,TRIAL_SOURCE,TRIAL_VERSION,TRIAL_PROMPT,TRIAL_ANCHOR,NORMAL_TRIAL_ADMITTED} from "../src/normal-trial-admitted.js";
test("single private session stages once, waits for signed plan, and dispatches exactly one mock request",async t=>{
  const closed=process.env.VIETLAW_TEST_CLOSED_WINDOW_DIR,accountId=process.env.VIETLAW_TEST_CT_ACCOUNT_ID,namespaceId=process.env.VIETLAW_TEST_CT_NAMESPACE_ID;
  if(!closed||!accountId||!namespaceId){t.skip("exact private closed proof and nonsecret resource fixture inputs not supplied");return;}
  const H=v=>createHash("sha256").update(v).digest("hex"),release="2d381b7d886f772a28b80e92eec65293ab98993ab1030fca6a495c612460611e";
  const old="32f788cd-628a-454c-a713-adf488cca906",rollback="ab483e3d-2b89-4c73-a3f9-a13746347f7f";
  const candidate="44444444-4444-4444-4444-444444444444",deployed="55555555-5555-5555-5555-555555555555";
  const editor="synthetic-editor",ro="synthetic-read-only",internal="s".repeat(43);
  const dir=await mkdtemp(join(closed,"synthetic-session-"));if(process.platform!=="win32")await chmod(dir,0o700);
  try{
    // Copy only exact no-secret expired proof and prior upload marker into the
    // disposable owner-private fixture; never publish their contents.
    for(const n of ["version-upload-attempt.jsonl","reviewed-controller-packet.expired-2c8691e9.json"])
      await copyFile(join(closed,n),join(dir,n));
    const key=await crypto.subtle.generateKey({name:"ECDSA",namedCurve:"P-256"},false,["sign","verify"]);
    const x=await crypto.subtle.exportKey("jwk",key.publicKey),jwk={kty:x.kty,crv:x.crv,x:x.x,y:x.y};
    const controlRaw=JSON.stringify({schema:1,reviewed:true,account_sha256:TRIAL_ACCOUNT,worker:TRIAL_WORKER,model:TRIAL_MODEL,
      policy_sha256:TRIAL_POLICY,candidate_manifest_sha256:TRIAL_MANIFEST,worker_release_sha256:release,source_sha256:TRIAL_SOURCE,
      prompt_sha256:TRIAL_PROMPT,document_version_sha256:TRIAL_VERSION,admin_public_jwk:jwk,admin_public_jwk_sha256:H(JSON.stringify(jwk))});
    const controlSha256=H(controlRaw),deadline=Date.now()+240000;
    await writeFile(join(dir,"reviewed-upload-session2-packet.json"),JSON.stringify({accountId,controlRaw,controlSha256,releaseSha256:release,
      window:"ND466_WINDOW2_OWNER_APPROVED",prior_deployment_id:rollback,prior_version_id:old,session_deadline_ms:deadline}),{mode:0o600});
    const modules=(names,ref)=>names.map(name=>({name,content_type:"application/javascript+module",
      content_base64:execFileSync("git",["show",ref+":worker/src/"+name]).toString("base64")}));
    const oldModules=modules(["admitted.js","index.js","quota.js"],"781bba84880be34e57f9e3b61556a90d3b0be1ce");
    const oldBindings=[{name:"AI",type:"ai"},{name:"QUOTA",type:"durable_object_namespace",namespace_id:namespaceId,class_name:"Quota"},
      {name:"ADMIN_BEARER_SECRET",type:"secret_text"},{name:"INTERNAL_BEARER_SECRET",type:"secret_text"},
      {name:"ENABLE_INFERENCE",type:"plain_text",text:"false"},{name:"ACCOUNT_PLAN_VERIFIED",type:"plain_text",text:"UNVERIFIED"}];
    const bindings=[...oldBindings,{name:"NORMAL_FREE_TRIAL_MODE",type:"plain_text",text:NORMAL_TRIAL_MODE},
      {name:"NORMAL_FREE_TRIAL_CONTROL_JSON",type:"plain_text",text:controlRaw},{name:"NORMAL_FREE_TRIAL_CONTROL_SHA256",type:"plain_text",text:controlSha256},
      {name:"CF_VERSION_METADATA",type:"version_metadata"}];
    const main={usage_model:"standard",compatibility_date:"2026-12-30",main_module:"index.js",migration_tag:"v1"};
    const pendingModules=modules(["admitted.js","free-provider-hard-stop.js","free-provider-reservation-candidate.js","index.js",
      "normal-free-trial.js","normal-trial-admitted.js","one-shot.js","quota.js","receipt-read.js"],"HEAD");
    let uploaded=0,posts=0,ready=false,planReceiptRaw,planReceiptSignature,publishPromise;
    const base="https://api.cloudflare.com/client/v4/accounts/"+accountId+"/workers/",deploy=base+"scripts/"+TRIAL_WORKER+"/deployments",versions=base+"workers/"+TRIAL_WORKER+"/versions";
    const json=(url,data,status=200)=>{const r=new Response(JSON.stringify(data),{status,headers:{"content-type":"application/json"}});Object.defineProperty(r,"url",{value:url});return r;};
    const api=(url,result,status=200)=>json(url,{success:true,result},status);
    async function publish(){
      const now=Date.now(),day=new Date(now).toISOString().slice(0,10),plan={schema:"FreeProviderHardStopV1",role:"ADMIN",account_sha256:TRIAL_ACCOUNT,
        plan:"free",model:TRIAL_MODEL,worker:TRIAL_WORKER,worker_deployment_id:deployed,worker_version_id:candidate,
        worker_release_sha256:release,policy_sha256:TRIAL_POLICY,candidate_manifest_sha256:TRIAL_MANIFEST,document_version_sha256:TRIAL_VERSION,
        source_sha256:TRIAL_SOURCE,prompt_sha256:TRIAL_PROMPT,plan_evidence_sha256:"9".repeat(64),provider_daily_cap_neurons:10000,meter_state:"unavailable",
        shared_headroom_verified:false,native_free_hard_stop_attested:true,native_binding_only_attested:true,model_free_available_attested:true,paid_path_absent_attested:true,
        utc_day:day,plan_observed_at_ms:now-500,issued_at_ms:now-250,expires_at_ms:now+120000};
      planReceiptRaw=JSON.stringify(plan);planReceiptSignature=Buffer.from(await crypto.subtle.sign({name:"ECDSA",hash:"SHA-256"},key.privateKey,
        new TextEncoder().encode(signedFreePlanMessage(planReceiptRaw)))).toString("base64url");
      const b={schema:"NormalFreeCallerJournalV1",policy:"FreeProviderHardStopV1",attempt_id:TRIAL_PROMPT,account_sha256:TRIAL_ACCOUNT,worker:TRIAL_WORKER,
        model:TRIAL_MODEL,worker_release_sha256:release,worker_version_id:candidate,worker_deployment_id:deployed,policy_sha256:TRIAL_POLICY,
        candidate_manifest_sha256:TRIAL_MANIFEST,document_version_sha256:TRIAL_VERSION,source_sha256:TRIAL_SOURCE,prompt_sha256:TRIAL_PROMPT,
        anchor:TRIAL_ANCHOR,prompt_token_bound:888,plan_receipt_sha256:H(planReceiptRaw),plan_observed_at_ms:plan.plan_observed_at_ms,expires_at_ms:plan.expires_at_ms};
      const packet={accountId,binding:b,expectedBindingSha256:normalJournalBindingSha256(b),approvedPolicySha256:TRIAL_POLICY,
        controlRaw,planReceiptRaw,planReceiptSignature};
      await writeFile(join(dir,"pending.json"),JSON.stringify(packet),{mode:0o600});await rename(join(dir,"pending.json"),join(dir,"reviewed-controller-packet.json"));ready=true;
    }
    const fetcher=async(url,opt)=>{
      const auth=opt.headers.authorization;
      if(url===deploy&&opt.method==="GET"){
        assert.ok([editor,ro].some(s=>auth==="Bearer "+s));
        if(ready)return api(url,{deployments:[{id:deployed,versions:[{version_id:candidate,percentage:100}]}]});
        const response=api(url,{deployments:[{id:rollback,versions:[{version_id:old,percentage:100}]}]});
        if(uploaded&&!publishPromise){publishPromise=(async()=>{for(let i=0;i<20;i++){try{const marker=JSON.parse(await readFile(join(dir,"single-session-window2-ready.json"),"utf8"));assert.equal(marker.version_id,candidate);assert.equal(marker.session_phase,"WAITING_INDEPENDENT_ADMIN");await publish();return;}catch(e){if(e?.code!=="ENOENT")throw e;}await new Promise(r=>setTimeout(r,50));}throw Error("READY_MARKER_TIMEOUT");})();}
        return response;
      }
      if(url===versions+"/"+old&&opt.method==="GET"){assert.equal(auth,"Bearer "+editor);return api(url,{id:old,...main,bindings:oldBindings});}
      if(url===versions+"/"+old+"?include=modules"&&opt.method==="GET"){assert.equal(auth,"Bearer "+ro);return api(url,{id:old,...main,bindings:oldBindings,modules:oldModules});}
      if(url===versions&&opt.method==="POST"){assert.equal(auth,"Bearer "+editor);assert.equal(++uploaded,1);const p=JSON.parse(opt.body);assert.equal(p.bindings.find(x=>x.name==="INTERNAL_BEARER_SECRET").text,internal);assert.ok(!p.migrations);return api(url,{id:candidate},201);}
      if(url===versions+"/"+candidate+"?include=modules"&&opt.method==="GET"){assert.equal(auth,"Bearer "+ro);return api(url,{id:candidate,...main,bindings,modules:pendingModules});}
      assert.equal(url,"https://vietlawopen-summary.cthungdiep.workers.dev/summarize");assert.equal(opt.method,"POST");assert.equal(auth,"Bearer "+internal);assert.equal(++posts,1);
      assert.deepEqual(JSON.parse(opt.body),{source_sha256:TRIAL_SOURCE,receipt_raw:planReceiptRaw,receipt_signature:planReceiptSignature});
      return json(url,{status:"DraftUnverified",source_sha256:TRIAL_SOURCE,prompt_sha256:TRIAL_PROMPT,document_version_sha256:TRIAL_VERSION,anchor:TRIAL_ANCHOR,
        model:TRIAL_MODEL,provider_receipt_id:TRIAL_PROMPT,reservation_id:TRIAL_PROMPT,reserved_project_neurons:160,policy_sha256:TRIAL_POLICY,
        candidate_manifest_sha256:TRIAL_MANIFEST,worker_release_sha256:release,worker_version_id:candidate,worker_deployment_id:deployed,
        plan_receipt_sha256:H(planReceiptRaw),draft:{bullets:[{text:"Synthetic",anchor:TRIAL_ANCHOR,exact_supporting_quote:NORMAL_TRIAL_ADMITTED[TRIAL_SOURCE].text}]},
        usage:{prompt_tokens:215,completion_tokens:50}});
    };
    const s={directory:dir,control_sha256:controlSha256,editor_token:editor,api_token:ro,internal_bearer:internal};
    const got=await runPrivateSingleSession(s,fetcher);await publishPromise;assert.equal(got.phase,"RECEIPT_VALIDATED");assert.equal(posts,1);assert.equal(uploaded,1);
    const phases=async n=>(await readFile(join(dir,n),"utf8")).trim().split("\n").map(x=>JSON.parse(x).phase);
    assert.deepEqual(await phases("version-upload-attempt-window2.jsonl"),["UPLOAD_STARTED","VERSION_UPLOADED_NOT_DEPLOYED"]);
    assert.deepEqual(await phases(TRIAL_PROMPT+".jsonl"),["READY","REQUEST_STARTED","RECEIPT_VALIDATED"]);
    assert.equal(JSON.parse(await readFile(join(dir,"single-session-window2-terminal.json"),"utf8")).phase,"RECEIPT_VALIDATED");
    await assert.rejects(runPrivateSingleSession(s,fetcher));assert.equal(posts,1);assert.equal(uploaded,1);
  }finally{await rm(dir,{recursive:true,force:true});}
});
