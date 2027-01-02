import { constants } from 'node:fs';
import { open, realpath, lstat } from 'node:fs/promises';
import { dirname, isAbsolute, join, relative, sep } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';
import { createInterface } from 'node:readline';
import { ADMITTED } from '../src/admitted.js';
import { MODEL, MAX_INPUT, rawPrompt, normalizedPromptByteBound } from '../src/index.js';
import { loadOneShot, signedMessage, verifyOneShot, activeAt, DEFERRED_STAGES } from '../src/one-shot.js';
import { validReceiptStatus } from '../src/receipt-read.js';

const HEX = /^[0-9a-f]{64}$/;
const inside = (root, target) => {
  const rel = relative(root, target);
  return rel !== '' && rel !== '..' && !rel.startsWith('..' + sep) && !isAbsolute(rel);
};

// No default persistence. The owner of the caller must keep the same private
// directory and attempt ID for the entire authorization, including recovery.
export async function privateScratch(directory) {
  if (typeof directory !== 'string' || !isAbsolute(directory)) throw Error('JOURNAL_PATH_REQUIRED');
  const [root, actual, repo] = await Promise.all([
    realpath(tmpdir()), realpath(directory), realpath(fileURLToPath(new URL('../../', import.meta.url))),
  ]);
  const entry = await lstat(directory);
  if (!entry.isDirectory() || entry.isSymbolicLink() || !inside(root, actual) || actual === repo || inside(repo, actual)) {
    throw Error('JOURNAL_PRIVATE_SCRATCH_REQUIRED');
  }
  // Windows mode bits do not encode ACLs: the caller must supply an existing
  // owner-private directory inside its own OS temp location (not a shared ACL).
  if (process.platform !== 'win32' && ((entry.mode & 0o077) !== 0 || entry.uid !== process.getuid())) {
    throw Error('JOURNAL_PRIVATE_SCRATCH_REQUIRED');
  }
  return actual;
}

export async function syncDirectory(directory) {
  // Node/Windows cannot fsync a directory handle. File fsync still provides
  // process-loss durability; do not assert power-loss metadata guarantees.
  if (process.platform === 'win32') return;
  const handle = await open(directory, constants.O_RDONLY | (constants.O_DIRECTORY ?? 0));
  try { await handle.sync(); } finally { await handle.close(); }
}

/**
 * Source-only caller primitive; no default transport, request construction or
 * authentication. preflight must be local-only; transport performs one request
 * at most (no automatic retry); validateReceipt verifies the exact request's
 * authenticated receipt and projects only the permitted metadata.
 * Existing/partial journal is a hard HOLD; never create another journal to retry.
 */
export async function dispatchOnceWithJournal({ directory, attemptId, pinSha256, preflight, transport, validateReceipt }) {
  if (typeof attemptId !== 'string' || !HEX.test(attemptId) ||
      typeof pinSha256 !== 'string' || !HEX.test(pinSha256) ||
      [preflight, transport, validateReceipt].some(f => typeof f !== 'function')) throw Error('JOURNAL_ARGUMENT_INVALID');
  const root = await privateScratch(directory);
  const path = join(root, `${attemptId}.jsonl`);
  // 'wx' is a persistent, exclusive attempt lock, not a reusable temp name.
  // Creation/open/sync failure must not enter transport.
  const handle = await open(path, 'wx', 0o600).catch(() => { throw Error('JOURNAL_CREATE_HOLD'); });
  async function append(phase, extra = {}) {
    const record = JSON.stringify({ attemptId, pinSha256, phase, utc: new Date().toISOString(), ...extra }) + '\n';
    const { bytesWritten } = await handle.write(record, null, 'utf8');
    if (bytesWritten !== Buffer.byteLength(record)) throw Error('JOURNAL_PARTIAL_WRITE_HOLD');
    await handle.sync();
  }
  try {
    await append('READY');
    await syncDirectory(dirname(path));
    // Nonsecret same-process control handshake. No transport on failure.
    if (await preflight() !== true) throw Error('PREFLIGHT_HOLD');
    await append('REQUEST_STARTED');
    let metadata;
    try {
      const response = await transport();
      metadata = await validateReceipt(response);
      // Never persist arbitrary receipt fields, exception text, bodies, or headers.
      const keys = ['kind', 'httpStatus', 'status', 'reservation_exists', 'reserved_project_neurons', 'outcome', 'reason'];
      if (!metadata || typeof metadata !== 'object' || Array.isArray(metadata) || Object.keys(metadata).length !== keys.length ||
          !keys.every(k => Object.hasOwn(metadata, k))) throw Error('INVALID_RECEIPT');
      const { kind, httpStatus, status, reservation_exists, reserved_project_neurons, outcome, reason } = metadata;
      const statusMetadata = { status, reservation_exists, reserved_project_neurons, outcome, reason };
      if (kind !== 'STATUS_ONLY' || httpStatus !== 200 || !validReceiptStatus(statusMetadata)) throw Error('INVALID_RECEIPT');
      const safe = { receiptKind: kind, httpStatus, ...statusMetadata };
      await append('RECEIPT_VALIDATED', safe);
      return Object.freeze({ phase: 'RECEIPT_VALIDATED', ...safe });
    } catch {
      // A receipt-write failure can leave a partial line: any malformed or
      // ambiguous journal must be held, not resumed. No raw exception retained.
      try { await append('UNCERTAIN', { reason: 'REQUEST_OR_RECEIPT_UNCONFIRMED' }); } catch { /* prior marker is sufficient to hold */ }
      throw Error('REQUEST_OR_RECEIPT_UNCONFIRMED_NO_RETRY');
    }
  } finally { await handle.close(); }
}

// Explicit future signed dispatch caller. The consumed historical permit is
// not renewed by this source. No default signer or network transport.
const SUMMARIZE_URL="https://vietlawopen-summary.cthungdiep.workers.dev/summarize";
const UUID=/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const hashText=text=>createHash("sha256").update(text,"utf8").digest("hex");
const exactKeys=(v,keys)=>v!==null&&typeof v==="object"&&!Array.isArray(v)&&Object.keys(v).length===keys.length&&keys.every(k=>Object.hasOwn(v,k));
const MAX_RECEIPT_BYTES=8192;
const MAX_DRAFT_BYTES=4096;
async function waitForControl(input,output,version,expiresAt){
  if(input?.isTTY!==true||typeof output?.write!=="function")return false;
  const lines=createInterface({input,terminal:false,crlfDelay:Infinity});
  const it=lines[Symbol.asyncIterator]();let timer;
  const expired=new Promise(resolve=>{timer=setTimeout(()=>resolve({done:true}),Math.max(0,expiresAt-Date.now()));});
  const next=()=>Promise.race([it.next(),expired]);
  try{
    const check=await next();
    if(check.done||check.value!=="CONTROL_CHECK"||Date.now()>=expiresAt)return false;
    // Public control handshake only. Never emit source, key, signature or draft.
    output.write("CONTROL_CHECK_PASS\n");
    const go=await next();
    return !go.done&&go.value==="GO "+version&&Date.now()<expiresAt;
  }catch{return false;}
  finally{clearTimeout(timer);lines.close();}
}
async function boundedReceipt(response,signal){
  if(!response||![200,503].includes(response.status)||response.url!==SUMMARIZE_URL||response.redirected!==false||
     !/^application\/json(?:\s*;\s*charset=utf-8)?$/i.test(response.headers?.get("content-type")??"")||!response.body?.getReader)throw Error("INVALID_RECEIPT");
  const len=response.headers.get("content-length");
  if(len!==null&&(!/^\d+$/.test(len)||Number(len)>MAX_RECEIPT_BYTES))throw Error("INVALID_RECEIPT");
  const reader=response.body.getReader();let total=0;const pieces=[];
  try{
    for(;;){
      if(signal.aborted)throw Error("TIMEOUT");
      const {done,value}=await reader.read();if(done)break;
      if(!(value instanceof Uint8Array)||value.byteLength>MAX_RECEIPT_BYTES-total)throw Error("INVALID_RECEIPT");
      total+=value.byteLength;pieces.push(Buffer.from(value));
    }
    const raw=new TextDecoder("utf-8",{fatal:true,ignoreBOM:true}).decode(Buffer.concat(pieces,total));
    const parsed=JSON.parse(raw);
    if(JSON.stringify(parsed)!==raw)throw Error("INVALID_RECEIPT");
    return parsed;
  }catch{void reader.cancel().catch(()=>{});throw Error("INVALID_RECEIPT");}
  finally{reader.releaseLock();}
}
function checkedOneShotMetadata(value,binding){
  const item=ADMITTED[binding.source_sha256];
  if(!item||item.anchor!=="d1"||item.document_version_sha256!==binding.document_version_sha256||item.prompt_sha256!==binding.prompt_sha256||
     hashText(JSON.stringify([item.document_version_sha256,item.anchor,item.text]))!==binding.source_sha256)throw Error("INVALID_RECEIPT");
  const prompt=rawPrompt(item.text,item.anchor,item.document_version_sha256),sourceBound=normalizedPromptByteBound(prompt);
  if(hashText(prompt)!==binding.prompt_sha256||sourceBound>MAX_INPUT)throw Error("INVALID_RECEIPT");
  if(!exactKeys(value,["status","source_sha256","prompt_sha256","document_version_sha256","anchor","model","provider_receipt_id","draft","usage"])||
    value.status!=="DraftUnverified"||value.source_sha256!==binding.source_sha256||value.prompt_sha256!==binding.prompt_sha256||
    value.document_version_sha256!==binding.document_version_sha256||value.anchor!=="d1"||value.model!==MODEL||
    value.provider_receipt_id!==binding.prompt_sha256||!exactKeys(value.usage,["prompt_tokens","completion_tokens"]))throw Error("INVALID_RECEIPT");
  const {prompt_tokens,completion_tokens}=value.usage;
  if(!Number.isSafeInteger(prompt_tokens)||prompt_tokens<1||prompt_tokens>sourceBound||
    !Number.isSafeInteger(completion_tokens)||completion_tokens<1||completion_tokens>500||
    Math.ceil((prompt_tokens*31876+completion_tokens*50488)/1_000_000)>160)throw Error("INVALID_RECEIPT");
  if(!exactKeys(value.draft,["bullets"])||!Array.isArray(value.draft.bullets)||value.draft.bullets.length<1||value.draft.bullets.length>6)throw Error("INVALID_RECEIPT");
  const draftBytes=JSON.stringify(value.draft);
  if(Buffer.byteLength(draftBytes)>MAX_DRAFT_BYTES)throw Error("INVALID_RECEIPT");
  for(const bullet of value.draft.bullets){
    if(!exactKeys(bullet,["text","anchor","exact_supporting_quote"])||typeof bullet.text!=="string"||!bullet.text.trim()||bullet.text.length>1024||
      bullet.anchor!=="d1"||typeof bullet.exact_supporting_quote!=="string"||!bullet.exact_supporting_quote.trim()||
      !item.text.includes(bullet.exact_supporting_quote))throw Error("INVALID_RECEIPT");
  }
  // Structural checks only (not semantic/legal truth). Exact draft digest
  // is evidence metadata, not permission to publish or recover the content.
  return {receiptKind:"ONE_SHOT_RESULT",httpStatus:200,status:"DraftUnverified",
    source_sha256:binding.source_sha256,prompt_sha256:binding.prompt_sha256,document_version_sha256:binding.document_version_sha256,
    anchor:"d1",model:MODEL,provider_receipt_id:binding.prompt_sha256,prompt_tokens,completion_tokens,
    bullet_count:value.draft.bullets.length,draft_sha256:hashText(draftBytes)};
}
/**
 * Only a separately authorized controller may supply an exact candidate
 * config/version and callbacks. Defaults use actual process stdin/stdout;
 * synthetic fixture streams are injected solely for tests. The callback
 * interface is internal, not a public route or caller-provided permission.
 * No automatic fetch/default signer. Any started attempt remains exclusive.
 */
export async function dispatchSignedOneShotWithJournal({
  mode,directory,attemptId,pinSha256,bindingEnv,versionId,sign,transport,
  controlInput=process.stdin,controlOutput=process.stdout
}){
  if(mode!=="SIGNED_ONE_SHOT"||typeof attemptId!=="string"||!HEX.test(attemptId)||
    typeof pinSha256!=="string"||!HEX.test(pinSha256)||typeof versionId!=="string"||!UUID.test(versionId)||
    typeof sign!=="function"||typeof transport!=="function")throw Error("JOURNAL_ARGUMENT_INVALID");
  const b=await loadOneShot(bindingEnv??{},Date.now());
  if(!b||b.one_shot_id!==attemptId||b.binding_sha256!==pinSha256)throw Error("CANDIDATE_BINDING_HOLD");
  const root=await privateScratch(directory),path=join(root,attemptId+".jsonl");
  const handle=await open(path,"wx",0o600).catch(()=>{throw Error("JOURNAL_CREATE_HOLD");});
  async function append(phase,extra={}){
    const record=JSON.stringify({attemptId,pinSha256,phase,utc:new Date().toISOString(),...extra})+"\n";
    const {bytesWritten}=await handle.write(record,null,"utf8");
    if(bytesWritten!==Buffer.byteLength(record))throw Error("JOURNAL_PARTIAL_WRITE_HOLD");
    await handle.sync();
  }
  try{
    await append("READY");
    await syncDirectory(dirname(path));
    if(!await waitForControl(controlInput,controlOutput,versionId,b.expires_at_ms)||!activeAt(b,Date.now()))throw Error("PREFLIGHT_HOLD");
    // The same immutable attempt lock predates all signing and network I/O.
    await append("REQUEST_STARTED");
    const abort=new AbortController();let timer;
    try{
      const task=async()=>{
        if(abort.signal.aborted||!activeAt(b,Date.now()))throw Error("EXPIRED");
        const signature=await sign(new TextEncoder().encode(signedMessage(b)));
        if(abort.signal.aborted||!activeAt(b,Date.now())||!await verifyOneShot(b,signature,Date.now()))throw Error("SIGNATURE_HOLD");
        if(abort.signal.aborted||!activeAt(b,Date.now()))throw Error("EXPIRED");
        const response=await transport({url:SUMMARIZE_URL,method:"POST",redirect:"error",
          headers:Object.freeze({"content-type":"application/json","x-vietlaw-one-shot-signature":signature}),
          body:JSON.stringify({source_sha256:b.source_sha256}),signal:abort.signal});
        const received=await boundedReceipt(response,abort.signal);
        if(abort.signal.aborted||!activeAt(b,Date.now()))throw Error("EXPIRED");
        if(response.status===503){
          if(!exactKeys(received,["status","one_shot_id","binding_sha256","stage"])||
             received.status!=="Deferred"||received.one_shot_id!==b.one_shot_id||
             received.binding_sha256!==b.binding_sha256||!DEFERRED_STAGES.includes(received.stage))throw Error("INVALID_RECEIPT");
          return Object.freeze({receiptKind:"ONE_SHOT_DEFERRED_STAGE",httpStatus:503,status:"Deferred",stage:received.stage});
        }
        return checkedOneShotMetadata(received,b);
      };
      const deadline=new Promise((_,reject)=>{timer=setTimeout(()=>{abort.abort();reject(Error("TIMEOUT"));},Math.min(120000,Math.max(0,b.expires_at_ms-Date.now())));});
      const safe=await Promise.race([task(),deadline]);
      if(!activeAt(b,Date.now()))throw Error("EXPIRED");
      const phase=safe.receiptKind==="ONE_SHOT_DEFERRED_STAGE"?"DEFERRED_STAGE_VALIDATED":"RECEIPT_VALIDATED";
      await append(phase,safe);
      return Object.freeze({phase,...safe});
    }catch{
      try{await append("UNCERTAIN",{reason:"REQUEST_OR_RECEIPT_UNCONFIRMED"});}catch{/* prior started marker is enough */}
      throw Error("REQUEST_OR_RECEIPT_UNCONFIRMED_NO_RETRY");
    }finally{clearTimeout(timer);abort.abort();}
  }finally{await handle.close();}
}
