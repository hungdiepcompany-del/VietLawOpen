import test from "node:test";
import assert from "node:assert/strict";
import { chmod, mkdtemp, readdir, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openNormalFreeJournal, normalJournalBindingSha256 } from "./normal-free-caller-journal.mjs";

test("normal Free offline journal fsyncs exact bounded phases and never replays or grants dispatch",async()=>{
  const dir=await mkdtemp(join(tmpdir(),"vietlaw-normal-free-journal-"));
  if(process.platform!=="win32")await chmod(dir,0o700);
  try{
    const H=c=>c.repeat(64), now=Date.parse("2027-01-02T06:00:00Z");
    const binding={schema:"NormalFreeCallerJournalV1",policy:"FreeProviderHardStopV1",
      attempt_id:H("f"),account_sha256:"7caae03142e7e3263725909a4556235d484d3ef4006486aa462274dfd82b79d9",
      worker:"vietlawopen-summary",model:"@cf/aisingapore/gemma-sea-lion-v4-27b-it",
      worker_release_sha256:H("a"),worker_version_id:"11111111-1111-1111-1111-111111111111",
      worker_deployment_id:"22222222-2222-2222-2222-222222222222",policy_sha256:H("b"),
      candidate_manifest_sha256:H("c"),document_version_sha256:H("d"),source_sha256:H("e"),
      prompt_sha256:H("f"),anchor:"synthetic_clause",prompt_token_bound:800,plan_receipt_sha256:H("9"),
      plan_observed_at_ms:now-1000,expires_at_ms:now+299000};
    const args=b=>({mode:"OFFLINE_NORMAL_FREE_JOURNAL",directory:dir,binding:b,
      expectedBindingSha256:normalJournalBindingSha256(b),clock:()=>now});
    const preflight=b=>({control:"OFFLINE_VERIFIED",binding_sha256:normalJournalBindingSha256(b),
      worker_version_id:b.worker_version_id,worker_deployment_id:b.worker_deployment_id,plan_receipt_sha256:b.plan_receipt_sha256});
    const metadata=b=>({receipt_kind:"NORMAL_FREE_DRAFT",http_status:200,status:"DraftUnverified",binding_sha256:normalJournalBindingSha256(b),
      worker_version_id:b.worker_version_id,worker_deployment_id:b.worker_deployment_id,worker_release_sha256:b.worker_release_sha256,
      policy_sha256:b.policy_sha256,candidate_manifest_sha256:b.candidate_manifest_sha256,source_sha256:b.source_sha256,
      prompt_sha256:b.prompt_sha256,document_version_sha256:b.document_version_sha256,anchor:b.anchor,model:b.model,
      plan_receipt_sha256:b.plan_receipt_sha256,reservation_id:b.attempt_id,provider_receipt_id:b.prompt_sha256,
      reserved_project_neurons:160,prompt_tokens:100,completion_tokens:50,bullet_count:1,draft_sha256:H("6")});
    const read=async b=>(await readFile(join(dir,b.attempt_id+".jsonl"),"utf8")).trim().split("\n").map(line=>JSON.parse(line));
    await assert.rejects(openNormalFreeJournal({...args(binding),mode:undefined}),/NORMAL_JOURNAL_OFF/);
    await assert.rejects(openNormalFreeJournal({...args(binding),expectedBindingSha256:H("0")}),/NORMAL_JOURNAL_BINDING_HOLD/);
    assert.deepEqual(await readdir(dir),[]);

    const j=await openNormalFreeJournal(args(binding));
    assert.deepEqual(j.ready,{phase:"READY",transport_authorized:false,dispatch_authorized:false});
    assert.deepEqual((await read(binding)).map(x=>x.phase),["READY"]);
    assert.equal((await j.markRequestStarted(preflight(binding))).dispatch_authorized,false);
    // The durable marker is readable before any hypothetical caller transport.
    assert.deepEqual((await read(binding)).map(x=>x.phase),["READY","REQUEST_STARTED"]);
    await assert.rejects(j.markRequestStarted(preflight(binding)),/NORMAL_JOURNAL_STATE_HOLD/);
    const terminal=await j.recordValidatedReceipt(metadata(binding));
    assert.equal(terminal.phase,"RECEIPT_VALIDATED");
    assert.equal(terminal.transport_authorized,false);
    assert.equal(terminal.dispatch_authorized,false);
    await j.close();
    const lines=await read(binding);
    assert.deepEqual(lines.map(x=>x.phase),["READY","REQUEST_STARTED","RECEIPT_VALIDATED"]);
    assert.equal(lines[2].provider_receipt_id,binding.prompt_sha256);
    assert.equal(lines[2].worker_version_id,binding.worker_version_id);
    assert.equal(lines[2].plan_receipt_sha256,binding.plan_receipt_sha256);
    assert.equal(lines[2].draft_sha256,H("6"));
    assert.ok(!Object.hasOwn(lines[2],"draft"));
    // Same attempt/prompt cannot restart even after a different release.
    await assert.rejects(openNormalFreeJournal(args({...binding,worker_release_sha256:H("7")})),/NORMAL_JOURNAL_EXISTING_HOLD/);

    const second={...binding,attempt_id:H("8"),prompt_sha256:H("8")};
    const j2=await openNormalFreeJournal(args(second));
    await j2.markRequestStarted(preflight(second));
    assert.equal((await j2.recordValidatedReceipt({...metadata(second),raw_body:"DO_NOT_STORE_FIXTURE"})).phase,"UNCERTAIN");
    await j2.close();
    const held=await read(second);
    assert.deepEqual(held.map(x=>x.phase),["READY","REQUEST_STARTED","UNCERTAIN"]);
    assert.equal(held[2].reason,"REQUEST_OR_RECEIPT_UNCONFIRMED");
    assert.ok(!JSON.stringify(held).includes("DO_NOT_STORE_FIXTURE"));
    await assert.rejects(openNormalFreeJournal(args(second)),/NORMAL_JOURNAL_EXISTING_HOLD/);

    const third={...binding,attempt_id:H("7"),prompt_sha256:H("7")};
    const j3=await openNormalFreeJournal(args(third));
    await j3.markRequestStarted(preflight(third));
    await j3.close(); // Missing actual receipt remains a durable hold.
    assert.deepEqual((await read(third)).map(x=>x.phase),["READY","REQUEST_STARTED","UNCERTAIN"]);
  }finally{await rm(dir,{recursive:true,force:true});}
});
