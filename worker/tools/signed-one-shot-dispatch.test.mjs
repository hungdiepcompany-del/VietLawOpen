import test from "node:test";
import assert from "node:assert/strict";
import {mkdtemp,readFile,readdir,unlink,rmdir} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {PassThrough} from "node:stream";
import {spawnSync} from "node:child_process";
import {createHash} from "node:crypto";
import {ADMITTED} from "../src/admitted.js";
import {dispatchSignedOneShotWithJournal} from "./one-shot-caller-journal.mjs";

const sha=s=>createHash("sha256").update(s).digest("hex");
const attemptId=sha("synthetic dispatch caller attempt"),versionId="11111111-2222-4333-8444-555555555555";
const source=Object.keys(ADMITTED)[0],item=ADMITTED[source];
const route="https://vietlawopen-summary.cthungdiep.workers.dev/summarize";
const draft={bullets:[{text:"SYNTHETIC_PRIVATE_DRAFT",anchor:"d1",exact_supporting_quote:"mỗi người phụ thuộc"}]};
const good={status:"DraftUnverified",source_sha256:source,prompt_sha256:item.prompt_sha256,document_version_sha256:item.document_version_sha256,anchor:"d1",
  model:item.tokenizer_model,provider_receipt_id:item.prompt_sha256,draft,usage:{prompt_tokens:270,completion_tokens:100}};
const path=d=>join(d,attemptId+".jsonl");
const records=async d=>(await readFile(path(d),"utf8")).trim().split("\n").map(JSON.parse);
async function fixture(t){
 const directory=await mkdtemp(join(tmpdir(),"vietlaw-signed-fixture-"));
 t.after(async()=>{for(const n of await readdir(directory)){assert.equal(n,attemptId+".jsonl");await unlink(join(directory,n));}await rmdir(directory);});
 return directory;
}
async function binding(lifetime=60000){
 const keys=await crypto.subtle.generateKey({name:"ECDSA",namedCurve:"P-256"},false,["sign","verify"]);
 assert.equal(keys.privateKey.extractable,false);
 const {kty,crv,x,y}=await crypto.subtle.exportKey("jwk",keys.publicKey),manifest=sha("test-only manifest");
 const utc=Date.now(),raw=JSON.stringify({schema:1,source_sha256:source,prompt_sha256:item.prompt_sha256,document_version_sha256:item.document_version_sha256,
   candidate_manifest_sha256:manifest,one_shot_id:attemptId,account_sha256:sha("cf-account:b01223fb07b64c8d64a5c68c1a3b28a7"),
   free_attestation_sha256:sha("synthetic only"),free_native_hard_stop_verified:true,issued_at_ms:utc-1,expires_at_ms:utc+lifetime,public_jwk:{kty,crv,x,y}});
 const pinSha256=sha(raw);
 return {pinSha256,bindingEnv:{ONE_SHOT_MODE:"signed-v1",ENABLE_INFERENCE:"false",ACCOUNT_PLAN_VERIFIED:"UNVERIFIED",ONE_SHOT_CANDIDATE_MANIFEST_SHA256:manifest,
   ONE_SHOT_BINDING_JSON:raw,ONE_SHOT_BINDING_SHA256:pinSha256},
   sign:async bytes=>Buffer.from(await crypto.subtle.sign({name:"ECDSA",hash:"SHA-256"},keys.privateKey,bytes)).toString("base64url")};
}
const mockResponse=(value,status=200)=>{const r=new Response(JSON.stringify(value),{status,headers:{"content-type":"application/json"}});return {status:r.status,url:route,redirected:false,headers:r.headers,body:r.body};};
async function options(directory,{go=versionId,tty=true,lifetime=60000}={}){
 const b=await binding(lifetime);
 const input=new PassThrough();input.isTTY=tty;
 let ack=0,controlProof;
 const output={write(line){assert.equal(line,"CONTROL_CHECK_PASS\n");ack++;
   controlProof=records(directory).then(r=>{assert.deepEqual(r.map(x=>x.phase),["READY"]);input.write("GO "+go+"\n");});}};
 input.write("CONTROL_CHECK\n");
 return {mode:"SIGNED_ONE_SHOT",directory,attemptId,versionId,...b,controlInput:input,controlOutput:output,ack:()=>ack,proof:()=>controlProof};
}
await test("exact signed dispatch needs durable READY and same-process control, fsync before signing and mock I/O",async t=>{
 const directory=await fixture(t),o=await options(directory);let calls=0,signs=0;
 const sign=async bytes=>{signs++;assert.deepEqual((await records(directory)).map(x=>x.phase),["READY","REQUEST_STARTED"]);return o.sign(bytes);};
 const transport=async req=>{calls++;assert.equal(signs,1);assert.equal(req.url,route);assert.equal(req.method,"POST");assert.equal(req.redirect,"error");
   assert.equal(req.body,JSON.stringify({source_sha256:source}));assert.ok(req.headers["x-vietlaw-one-shot-signature"]);assert.ok(req.signal);
   assert.deepEqual((await records(directory)).map(x=>x.phase),["READY","REQUEST_STARTED"]);return mockResponse(good);};
 const result=await dispatchSignedOneShotWithJournal({...o,sign,transport});
 await o.proof();assert.equal(o.ack(),1);assert.equal(calls,1);assert.equal(result.receiptKind,"ONE_SHOT_RESULT");assert.equal(result.status,"DraftUnverified");assert.equal(result.draft_sha256,sha(JSON.stringify(draft)));assert.equal(result.bullet_count,1);
 const r=await records(directory);assert.deepEqual(r.map(x=>x.phase),["READY","REQUEST_STARTED","RECEIPT_VALIDATED"]);
 assert.deepEqual(Object.keys(r[2]).sort(),["attemptId","pinSha256","phase","utc","receiptKind","httpStatus","status","source_sha256","prompt_sha256","document_version_sha256","anchor","model","provider_receipt_id","prompt_tokens","completion_tokens","bullet_count","draft_sha256"].sort());
 const raw=await readFile(path(directory),"utf8");for(const forbidden of ["SYNTHETIC_PRIVATE_DRAFT",draft.bullets[0].exact_supporting_quote,item.text,"x-vietlaw-one-shot-signature","public_jwk"])assert.ok(!raw.includes(forbidden));
 await assert.rejects(dispatchSignedOneShotWithJournal({...o,sign,transport}),/JOURNAL_CREATE_HOLD/);assert.equal(calls,1);
});
await test("non-TTY or wrong GO prevents sign/send and preserves exclusive READY hold",async t=>{
 for(const config of [{tty:false},{go:"11111111-2222-4333-8444-555555555556"}]){
   const directory=await fixture(t),o=await options(directory,config);let calls=0;
   const no=async()=>{calls++;throw Error("unexpected");};
   await assert.rejects(dispatchSignedOneShotWithJournal({...o,sign:no,transport:no}),/PREFLIGHT_HOLD/);
   assert.deepEqual((await records(directory)).map(x=>x.phase),["READY"]);assert.equal(calls,0);
   await assert.rejects(dispatchSignedOneShotWithJournal({...o,sign:no,transport:no}),/JOURNAL_CREATE_HOLD/);
 }
});
await test("mismatched response or timed-out send is durable uncertainty, no replay",async t=>{
 for(const fail of ["receipt","quote","extra","timeout"]){
   const directory=await fixture(t),o=await options(directory,{lifetime:fail==="timeout"?600:60000});let calls=0;
   const transport=async req=>{calls++;return fail==="receipt"?mockResponse({...good,provider_receipt_id:sha("wrong receipt")}):fail==="quote"?mockResponse({...good,draft:{bullets:[{...draft.bullets[0],exact_supporting_quote:"not found"}]}}):fail==="extra"?mockResponse({...good,extra:"bad"}):new Promise((_,reject)=>req.signal.addEventListener("abort",()=>reject(Error("mock timeout")),{once:true}));};
   await assert.rejects(dispatchSignedOneShotWithJournal({...o,transport}),/REQUEST_OR_RECEIPT_UNCONFIRMED_NO_RETRY/);
   assert.equal(calls,1);const r=await records(directory);assert.deepEqual(r.map(x=>x.phase),["READY","REQUEST_STARTED","UNCERTAIN"]);
   assert.equal(r[2].reason,"REQUEST_OR_RECEIPT_UNCONFIRMED");assert.ok(!(await readFile(path(directory),"utf8")).includes("mock timeout"));
   // Expired authorization can fail before opening, but never send again.
   await assert.rejects(dispatchSignedOneShotWithJournal({...o,transport}),/JOURNAL_CREATE_HOLD|CANDIDATE_BINDING_HOLD/);assert.equal(calls,1);
 }
});
await test("terminal signed metadata survives abrupt process loss before tool result",async t=>{
 const directory=await fixture(t);
 // Reconstruct only a test binding/key in the isolated child; no live keys,
 // no fetch, no private key or signature ever emitted.
 const moduleURL=new URL("./one-shot-caller-journal.mjs",import.meta.url).href;
 const script=`import {dispatchSignedOneShotWithJournal} from ${JSON.stringify(moduleURL)};
 import {PassThrough} from 'node:stream';import {createHash} from 'node:crypto';
 const sha=s=>createHash('sha256').update(s).digest('hex'),attemptId=${JSON.stringify(attemptId)},versionId=${JSON.stringify(versionId)},source=${JSON.stringify(source)},good=${JSON.stringify(good)};
 const key=await crypto.subtle.generateKey({name:'ECDSA',namedCurve:'P-256'},false,['sign','verify']);
 const {kty,crv,x,y}=await crypto.subtle.exportKey('jwk',key.publicKey);const manifest=sha('test manifest'),now=Date.now();
 const raw=JSON.stringify({schema:1,source_sha256:source,prompt_sha256:good.prompt_sha256,document_version_sha256:good.document_version_sha256,
 candidate_manifest_sha256:manifest,one_shot_id:attemptId,account_sha256:sha('cf-account:b01223fb07b64c8d64a5c68c1a3b28a7'),free_attestation_sha256:sha('test'),
 free_native_hard_stop_verified:true,issued_at_ms:now-1,expires_at_ms:now+60000,public_jwk:{kty,crv,x,y}});
 const pinSha256=sha(raw),input=new PassThrough();input.isTTY=true;input.write('CONTROL_CHECK\\n');
 await dispatchSignedOneShotWithJournal({mode:'SIGNED_ONE_SHOT',directory:${JSON.stringify(directory)},attemptId,pinSha256,versionId,
 bindingEnv:{ONE_SHOT_MODE:'signed-v1',ENABLE_INFERENCE:'false',ACCOUNT_PLAN_VERIFIED:'UNVERIFIED',ONE_SHOT_CANDIDATE_MANIFEST_SHA256:manifest,ONE_SHOT_BINDING_JSON:raw,ONE_SHOT_BINDING_SHA256:pinSha256},
 controlInput:input,controlOutput:{write(){input.write('GO '+versionId+'\\n')}},
 sign:async bytes=>Buffer.from(await crypto.subtle.sign({name:'ECDSA',hash:'SHA-256'},key.privateKey,bytes)).toString('base64url'),
 transport:async()=>{const res=new Response(JSON.stringify(good),{headers:{'content-type':'application/json'}});return{url:${JSON.stringify(route)},status:200,redirected:false,headers:res.headers,body:res.body};}});process.exit(76);`;
 const child=spawnSync(process.execPath,["--input-type=module","-e",script],{encoding:"utf8",timeout:10000});
 assert.equal(child.status,76);assert.equal(child.stdout,"");
 const r=await records(directory);assert.deepEqual(r.map(x=>x.phase),["READY","REQUEST_STARTED","RECEIPT_VALIDATED"]);assert.equal(r[2].draft_sha256,sha(JSON.stringify(draft)));
 let calls=0;const o=await options(directory);await assert.rejects(dispatchSignedOneShotWithJournal({...o,transport:()=>{calls++;}}),/JOURNAL_CREATE_HOLD/);assert.equal(calls,0);
});

await test("503 only yields exact private bounded stage, never DraftUnverified or replay",async t=>{
 for(const stage of ["BEFORE_RESERVATION","RESERVATION_UNCONFIRMED","RESERVED_BEFORE_AI","AI_OR_RESULT_UNCONFIRMED","FINISH_UNCONFIRMED"]){
   const directory=await fixture(t),o=await options(directory);let calls=0;
   const transport=async()=>{calls++;return mockResponse({status:"Deferred",one_shot_id:attemptId,binding_sha256:o.pinSha256,stage},503);};
   const result=await dispatchSignedOneShotWithJournal({...o,transport});
   assert.deepEqual(result,{phase:"DEFERRED_STAGE_VALIDATED",receiptKind:"ONE_SHOT_DEFERRED_STAGE",httpStatus:503,status:"Deferred",stage});
   const r=await records(directory);assert.deepEqual(r.map(x=>x.phase),["READY","REQUEST_STARTED","DEFERRED_STAGE_VALIDATED"]);assert.equal(r[2].stage,stage);assert.ok(!Object.hasOwn(r[2],"usage"));
   await assert.rejects(dispatchSignedOneShotWithJournal({...o,transport}),/JOURNAL_CREATE_HOLD/);assert.equal(calls,1);
 }
});
await test("generic, wrong-pin, wrong-status, unknown-stage and expanded 503 remain unconfirmed",async t=>{
 for(const kind of ["generic","wrongPin","wrongId","wrongStatus","unknownStage","extra"]){
   const directory=await fixture(t),o=await options(directory);let calls=0;
   const transport=async()=>{calls++;const valid={status:"Deferred",one_shot_id:attemptId,binding_sha256:o.pinSha256,stage:"RESERVATION_UNCONFIRMED"};const value=kind==="generic"?{status:"Deferred"}:kind==="wrongPin"?{...valid,binding_sha256:sha("bad")}:kind==="wrongId"?{...valid,one_shot_id:sha("bad")}:kind==="unknownStage"?{...valid,stage:"SECRET_RAW_ERROR"}:kind==="extra"?{...valid,error:"SECRET_RAW_ERROR"}:valid;return mockResponse(value,kind==="wrongStatus"?200:503);};
   await assert.rejects(dispatchSignedOneShotWithJournal({...o,transport}),/REQUEST_OR_RECEIPT_UNCONFIRMED_NO_RETRY/);assert.equal(calls,1);
   const r=await records(directory);assert.deepEqual(r.map(x=>x.phase),["READY","REQUEST_STARTED","UNCERTAIN"]);assert.ok(!(await readFile(path(directory),"utf8")).includes("SECRET_RAW_ERROR"));
 }
});
