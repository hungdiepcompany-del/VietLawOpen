import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, readFile, readdir, unlink, rmdir } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { dispatchOnceWithJournal } from './one-shot-caller-journal.mjs';

const attemptId = 'a'.repeat(64);
const pinSha256 = 'b'.repeat(64);
const journal = dir => join(dir, `${attemptId}.jsonl`);
const phases = async dir => (await readFile(journal(dir), 'utf8')).trim().split('\n').map(JSON.parse);
const fixture = async (t) => {
  const directory = await mkdtemp(join(tmpdir(), 'vietlaw-caller-fixture-'));
  t.after(async () => {
    for (const name of await readdir(directory)) {
      assert.equal(name, `${attemptId}.jsonl`);
      await unlink(join(directory, name));
    }
    await rmdir(directory);
  });
  return directory;
};
const options = directory => ({ directory, attemptId, pinSha256, preflight: async () => true,
  transport: async () => ({}), validateReceipt: async () => ({ kind: 'STATUS_ONLY', httpStatus: 200, status: 'Unknown', reservation_exists: null, reserved_project_neurons: null, outcome: null, reason: 'EXPIRED_OR_UNAVAILABLE' }) });

await test('exclusive, durable started marker before injected I/O; sanitize receipt; never replay', async t => {
  const directory = await fixture(t);
  let calls = 0;
  const dispatch = { ...options(directory), transport: async () => {
    calls++;
    assert.deepEqual((await phases(directory)).map(x => x.phase), ['READY', 'REQUEST_STARTED']);
    return { raw: 'SYNTHETIC_SENSITIVE_RAW' };
  }, validateReceipt: async () => ({ kind: 'STATUS_ONLY', httpStatus: 200, status: 'Finished', reservation_exists: true, reserved_project_neurons: 160, outcome: 'success', reason: null }) };
  assert.equal((await dispatchOnceWithJournal(dispatch)).phase, 'RECEIPT_VALIDATED');
  await assert.rejects(dispatchOnceWithJournal(dispatch), /JOURNAL_CREATE_HOLD/);
  assert.equal(calls, 1);
  const records = await phases(directory);
  assert.deepEqual(records.map(x => x.phase), ['READY', 'REQUEST_STARTED', 'RECEIPT_VALIDATED']);
  assert.equal(records[2].httpStatus, 200);
  assert.equal(records[2].status, 'Finished');
  assert.equal(records[2].reserved_project_neurons, 160);
  assert.equal(records[2].outcome, 'success');
  assert.equal((await readFile(journal(directory), 'utf8')).includes('SYNTHETIC_SENSITIVE_RAW'), false);
  assert.deepEqual(Object.keys(records[2]).sort(), ['attemptId','httpStatus','phase','pinSha256','receiptKind','utc','status','reservation_exists','reserved_project_neurons','outcome','reason'].sort());
  for (const record of records) {
    assert.equal(record.attemptId, attemptId); assert.equal(record.pinSha256, pinSha256);
    assert.equal(new Date(record.utc).toISOString(), record.utc);
  }
});

await test('failed creation or preflight never enters transport', async t => {
  const directory = await fixture(t);
  let calls = 0;
  const dispatch = { ...options(directory), transport: async () => { calls++; } };
  await assert.rejects(dispatchOnceWithJournal({ ...dispatch, directory: undefined }), /JOURNAL_PATH_REQUIRED/);
  await assert.rejects(dispatchOnceWithJournal({ ...dispatch, directory: process.cwd() }), /JOURNAL_PRIVATE_SCRATCH_REQUIRED/);
  await assert.rejects(dispatchOnceWithJournal({ ...dispatch, preflight: async () => false }), /PREFLIGHT_HOLD/);
  assert.deepEqual((await phases(directory)).map(x => x.phase), ['READY']);
  await assert.rejects(dispatchOnceWithJournal(dispatch), /JOURNAL_CREATE_HOLD/);
  assert.equal(calls, 0);
});

await test('transport failure or lost receipt is UNCERTAIN with fixed reason only', async t => {
  const directory = await fixture(t);
  await assert.rejects(dispatchOnceWithJournal({ ...options(directory), validateReceipt: async () => {
    throw Error('SYNTHETIC_RAW_ERROR_NOT_FOR_PERSISTENCE');
  } }), /REQUEST_OR_RECEIPT_UNCONFIRMED_NO_RETRY/);
  const records = await phases(directory);
  assert.deepEqual(records.map(x => x.phase), ['READY', 'REQUEST_STARTED', 'UNCERTAIN']);
  assert.equal(records[2].reason, 'REQUEST_OR_RECEIPT_UNCONFIRMED');
  assert.equal((await readFile(journal(directory), 'utf8')).includes('SYNTHETIC_RAW'), false);
});

await test('abrupt child process exit before tool result leaves started marker and blocks new invocation', async t => {
  const directory = await fixture(t);
  const source = `import {dispatchOnceWithJournal} from ${JSON.stringify(new URL('./one-shot-caller-journal.mjs', import.meta.url).href)};
    await dispatchOnceWithJournal({directory:${JSON.stringify(directory)},attemptId:${JSON.stringify(attemptId)},pinSha256:${JSON.stringify(pinSha256)},
      preflight:()=>true,transport:()=>process.exit(75),validateReceipt:()=>{throw Error('NOT_REACHED')}});`;
  const result = spawnSync(process.execPath, ['--input-type=module', '-e', source], { encoding: 'utf8', timeout: 10000 });
  assert.equal(result.status, 75);
  assert.deepEqual((await phases(directory)).map(x => x.phase), ['READY', 'REQUEST_STARTED']);
  let calls = 0;
  await assert.rejects(dispatchOnceWithJournal({ ...options(directory), transport: async () => {calls++;} }), /JOURNAL_CREATE_HOLD/);
  assert.equal(calls, 0);
});

await test('unexpected fields or contradictory status never create a validated record', async t => {
  for (const metadata of [
    { kind: 'STATUS_ONLY', httpStatus: 200, status: 'NoClaim', reservation_exists: false, reserved_project_neurons: null, outcome: null, reason: null, unexpected: 'SYNTHETIC_RAW' },
    { kind: 'STATUS_ONLY', httpStatus: 200, status: 'Finished', reservation_exists: false, reserved_project_neurons: null, outcome: 'success', reason: null },
    { kind: 'STATUS_ONLY', httpStatus: 200, status: 'Unknown', reservation_exists: null, reserved_project_neurons: null, outcome: null, reason:'SYNTHETIC_RAW' },
    { kind: 'STATUS_ONLY', httpStatus: 200, status: 'NoClaim', reservation_exists: false, reserved_project_neurons: null, outcome: null, reason:'QUERY_ERROR' },
  ]) {
    const directory = await fixture(t);
    await assert.rejects(dispatchOnceWithJournal({ ...options(directory), validateReceipt: async () => metadata }), /REQUEST_OR_RECEIPT_UNCONFIRMED_NO_RETRY/);
    assert.deepEqual((await phases(directory)).map(x => x.phase), ['READY','REQUEST_STARTED','UNCERTAIN']);
    assert.equal((await readFile(journal(directory), 'utf8')).includes('SYNTHETIC_RAW'), false);
  }
});

await test('terminal bounded status persisted before abrupt loss of tool output', async t => {
  const directory = await fixture(t);
  const source = `import {dispatchOnceWithJournal} from ${JSON.stringify(new URL('./one-shot-caller-journal.mjs', import.meta.url).href)};
    await dispatchOnceWithJournal({directory:${JSON.stringify(directory)},attemptId:${JSON.stringify(attemptId)},pinSha256:${JSON.stringify(pinSha256)},
      preflight:()=>true,transport:()=>({}),validateReceipt:()=>({kind:'STATUS_ONLY',httpStatus:200,status:'Unknown',reservation_exists:null,reserved_project_neurons:null,outcome:null,reason:'SINGLETON_ABSENT_RESERVATION_SCHEMA_MATCHED'})});process.exit(76);`;
  const result = spawnSync(process.execPath, ['--input-type=module', '-e', source], { encoding: 'utf8', timeout: 10000 });
  assert.equal(result.status, 76);
  const records = await phases(directory);
  assert.deepEqual(records.map(x => x.phase), ['READY','REQUEST_STARTED','RECEIPT_VALIDATED']);
  const { status, reservation_exists, reserved_project_neurons, outcome, reason } = records[2];
  assert.deepEqual({ status, reservation_exists, reserved_project_neurons, outcome, reason }, { status:'Unknown', reservation_exists:null, reserved_project_neurons:null,outcome:null,reason:'SINGLETON_ABSENT_RESERVATION_SCHEMA_MATCHED' });
  let calls = 0;
  await assert.rejects(dispatchOnceWithJournal({ ...options(directory), transport: async () => {calls++;} }), /JOURNAL_CREATE_HOLD/);
  assert.equal(calls, 0);
});