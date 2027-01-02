import test from "node:test";
import assert from "node:assert/strict";
import {mkdtemp,mkdir,readdir,readFile,stat,rm,realpath} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {execFileSync} from "node:child_process";
import {normalJournalBindingSha256,openNormalFreeJournal} from "../tools/normal-free-caller-journal.mjs";
import {dispatchReviewedSignedNormalTrial,signedTransportDetail} from "../tools/normal-free-trial-controller.mjs";
import {TRIAL_SOURCE,TRIAL_VERSION,TRIAL_PROMPT,TRIAL_POLICY,TRIAL_MANIFEST,TRIAL_ANCHOR,TRIAL_PROMPT_BOUND} from "../src/normal-trial-admitted.js";
import {TRIAL_ACCOUNT,TRIAL_WORKER,TRIAL_MODEL} from "../src/normal-free-trial.js";

// Prior successful synthetic admission/Worker/DO fixture is preserved in the
// exact approved historical commit 3ec53ff. This release retires that attempted
// source; exercise only fail-closed caller plus a different synthetic journal.
test("retired signed source stays closed; distinct synthetic cloud private journal records only bounded transport detail",async()=>{
  const now=Date.now(),expiry=now+120000;
  const b={schema:"NormalFreeCallerJournalV1",policy:"FreeProviderHardStopV1",
    attempt_id:TRIAL_PROMPT,account_sha256:TRIAL_ACCOUNT,worker:TRIAL_WORKER,model:TRIAL_MODEL,
    worker_release_sha256:"a".repeat(64),worker_version_id:"22222222-2222-2222-2222-222222222222",
    worker_deployment_id:"11111111-1111-1111-1111-111111111111",policy_sha256:TRIAL_POLICY,
    candidate_manifest_sha256:TRIAL_MANIFEST,document_version_sha256:TRIAL_VERSION,source_sha256:TRIAL_SOURCE,
    prompt_sha256:TRIAL_PROMPT,anchor:TRIAL_ANCHOR,prompt_token_bound:TRIAL_PROMPT_BOUND,
    plan_receipt_sha256:"b".repeat(64),plan_observed_at_ms:now-50,expires_at_ms:expiry};
  assert.throws(()=>normalJournalBindingSha256(b),/NORMAL_JOURNAL_BINDING_INVALID/);
  let posts=0;
  await assert.rejects(dispatchReviewedSignedNormalTrial({mode:"AUTHORIZED_NQ54_SIGNED_NORMAL_TRIAL_V1",fetcher:async()=>{posts++;}}),/NQ54_CONTROLLER_RETIRED_NO_RETRY/);
  assert.equal(posts,0);
  const synthetic={...b,attempt_id:"5".repeat(64),source_sha256:"3".repeat(64),document_version_sha256:"4".repeat(64),prompt_sha256:"5".repeat(64),
    policy_sha256:"6".repeat(64),candidate_manifest_sha256:"7".repeat(64)};
  const oldTmp=process.env.TMPDIR, configured=process.env.VIETLAW_TEST_CLOUD_WORKSPACE;
  let workspace,privateRoot,temporaryWorkspace=false,dir;
  try{
    if(process.platform==="linux"){
      if(configured){workspace=await realpath(configured);privateRoot=await realpath(tmpdir());}
      else{
        workspace=await mkdtemp(join(tmpdir(),"vietlaw-cloud-test-workspace-"));temporaryWorkspace=true;
        privateRoot=join(workspace,"private");await mkdir(privateRoot,{mode:0o700});process.env.TMPDIR=privateRoot;
      }
    }
    dir=await mkdtemp(join(tmpdir(),"vietlaw-synthetic-cloud-journal-"));
    const custody=process.platform==="linux"?{workspaceRoot:workspace,privateRoot}:undefined;
    const bindingSha=normalJournalBindingSha256(synthetic),args={mode:"REVIEWED_SIGNED_NORMAL_FREE_TRIAL_JOURNAL",directory:dir,binding:synthetic,expectedBindingSha256:bindingSha};
    if(process.platform==="linux"){
      assert.equal((await stat(privateRoot)).mode&0o077,0);
      await assert.rejects(openNormalFreeJournal(args),/CLOUD_JOURNAL_CUSTODY_HOLD/);
      assert.deepEqual(await readdir(dir),[]);
    }
    // Two distinct synthetic processes produce only public hashes, never
    // private key bytes; process termination ends key custody. No real roles.
    const keyCode=`const k=await crypto.subtle.generateKey({name:"ECDSA",namedCurve:"P-256"},false,["sign","verify"]);if(k.privateKey.extractable)throw Error("KEY");const pub=await crypto.subtle.exportKey("jwk",k.publicKey);const h=Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256",new TextEncoder().encode(JSON.stringify(pub)))),x=>x.toString(16).padStart(2,"0")).join("");console.log(JSON.stringify({pid:process.pid,public_sha256:h,extractable:k.privateKey.extractable}));`;
    const role=()=>JSON.parse(execFileSync(process.execPath,["--input-type=module","-e",keyCode],{encoding:"utf8"}));
    const admin=role(),internal=role();assert.notEqual(admin.pid,internal.pid);assert.notEqual(admin.public_sha256,internal.public_sha256);assert.equal(admin.extractable,false);assert.equal(internal.extractable,false);
    const j=await openNormalFreeJournal({...args,cloudCustody:custody});
    await j.markRequestStarted({control:"LIVE_SIGNED_VERIFIED",binding_sha256:bindingSha,worker_version_id:synthetic.worker_version_id,
      worker_deployment_id:synthetic.worker_deployment_id,plan_receipt_sha256:synthetic.plan_receipt_sha256});
    const err=Object.assign(new TypeError("UNTRUSTED_PRIVATE_URL_AND_MESSAGE"),{cause:{code:"ECONNRESET",message:"UNTRUSTED_PRIVATE_CAUSE"}});
    assert.equal(signedTransportDetail(err),"SOCKET_UNCONFIRMED");
    assert.equal(signedTransportDetail({cause:{code:"UNTRUSTED_PRIVATE_CODE"}}),"OTHER_UNCONFIRMED");
    assert.equal(signedTransportDetail({cause:{code:"ENOTFOUND"}}),"DNS_UNCONFIRMED");
    const held=await j.recordUncertain({transport_class:"TRANSPORT_UNCONFIRMED",http_status:null,transport_detail:signedTransportDetail(err)});
    assert.equal(held.phase,"UNCERTAIN");assert.equal(held.dispatch_authorized,false);await j.close();
    const raw=await readFile(join(dir,synthetic.attempt_id+".jsonl"),"utf8"),rows=raw.trim().split("\n").map(JSON.parse);
    assert.deepEqual(rows.map(r=>r.phase),["READY","REQUEST_STARTED","UNCERTAIN"]);
    assert.equal(rows[2].transport_detail,"SOCKET_UNCONFIRMED");assert.equal(rows[2].http_status,null);assert.ok(!raw.includes("UNTRUSTED_PRIVATE"));
    await assert.rejects(openNormalFreeJournal({...args,cloudCustody:custody}),/NORMAL_JOURNAL_EXISTING_HOLD/);
    assert.equal(posts,0);
  }finally{
    if(dir)await rm(dir,{recursive:true,force:true});
    if(temporaryWorkspace&&workspace){if(oldTmp===undefined)delete process.env.TMPDIR;else process.env.TMPDIR=oldTmp;await rm(workspace,{recursive:true,force:true});}
  }
});
