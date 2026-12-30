import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { MODEL, rawPrompt, AUTHOR_TOKENIZER_REVISION } from "../src/index.js";
import { plan } from "../ops/plan-changed.mjs";
const h = x => createHash("sha256").update(x).digest("hex");
const ledger = records => ({schema:1,records});
function entry(text) {
  const version=h("mock"), anchor="mock";
  return [h(JSON.stringify([version,anchor,text])),{text,anchor,document_version_sha256:version,permission_reviewed:true,
    prompt_sha256:h(rawPrompt(text,anchor,version)),tokenizer_model:MODEL,author_tokenizer_revision:AUTHOR_TOKENIZER_REVISION,author_raw_tokens:99,author_bos_tokens:100}];
}
test("no ledger is not proof of no prior work; no admissions means no work",()=>{
  assert.equal(plan({},undefined).reason,"missing-ledger"); assert.equal(plan({},ledger([])).reason,"no-change");
  assert.equal(plan({},ledger([{}])).reason,"invalid-ledger");
});
test("one deterministic candidate, never a dispatch, and no text",()=>{
  const a=entry("Synthetic A"), b=entry("Synthetic B");
  const x=plan(Object.fromEntries([b,a]),ledger([]));
  assert.deepEqual(x,plan(Object.fromEntries([a,b]),ledger([]))); assert.equal(x.status,"CandidateOnly");
  assert.equal(x.dispatch,false); assert.equal(x.candidate.source_sha256,[a[0],b[0]].sort()[0]);
  assert.ok(!JSON.stringify(x).includes("Synthetic"));
});
test("all attempts including unknown or failed suppress replay; changed admitted text can be planned",()=>{
  const a=entry("Fixture A"), b=entry("Fixture B");
  for(const state of ["reserved","draft","unknown","rejected","rate_limited","failed"]){
    const l=ledger([{source_sha256:a[0],prompt_sha256:a[1].prompt_sha256,state}]);
    assert.equal(plan(Object.fromEntries([a]),l).reason,"no-change");
    assert.equal(plan(Object.fromEntries([a,b]),l).candidate.source_sha256,b[0]);
  }
});
test("unreviewed, token overflow or tampered bytes deny the whole batch",()=>{
  for(const patch of [{permission_reviewed:false},{author_raw_tokens:4001},{text:"changed"}]){
    const a=entry("Fixture");Object.assign(a[1],patch);
    assert.equal(plan(Object.fromEntries([a,entry("Other")]),ledger([])).status,"Deferred");
  }
});
