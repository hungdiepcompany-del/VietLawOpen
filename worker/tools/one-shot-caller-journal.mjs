import { constants } from 'node:fs';
import { open, realpath, lstat } from 'node:fs/promises';
import { dirname, isAbsolute, join, relative, sep } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import { validReceiptStatus } from '../src/receipt-read.js';

const HEX = /^[0-9a-f]{64}$/;
const inside = (root, target) => {
  const rel = relative(root, target);
  return rel !== '' && rel !== '..' && !rel.startsWith('..' + sep) && !isAbsolute(rel);
};

// No default persistence. The owner of the caller must keep the same private
// directory and attempt ID for the entire authorization, including recovery.
async function privateScratch(directory) {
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

async function syncDirectory(directory) {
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
