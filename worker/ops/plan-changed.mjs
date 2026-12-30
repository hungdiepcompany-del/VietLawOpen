// No transport, secrets, usage attestations, legal text output, or write operations.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { ADMITTED } from "../src/admitted.js";
import { MODEL, rawPrompt, AUTHOR_TOKENIZER_REVISION, MAX_INPUT, normalizedPromptByteBound } from "../src/index.js";
const hash = s => createHash("sha256").update(s, "utf8").digest("hex");
const hex = s => typeof s === "string" && /^[a-f0-9]{64}$/.test(s);
const defer = reason => ({status:"Deferred", reason, dispatch:false});
const outcomes = new Set(["reserved","draft","unknown","rejected","rate_limited","failed"]);
export function plan(admitted, ledger) {
  if (!ledger || ledger.schema !== 1 || !Array.isArray(ledger.records)) return defer("missing-ledger");
  const seen = new Set();
  for (const r of ledger.records) {
    if (!r || !hex(r.source_sha256) || !hex(r.prompt_sha256) || !outcomes.has(r.state))
      return defer("invalid-ledger");
    seen.add(r.source_sha256 + ":" + r.prompt_sha256);
  }
  const candidates = [];
  for (const source of Object.keys(admitted).sort()) {
    const i = admitted[source];
    if (!i || !hex(source) || !hex(i.document_version_sha256) || !hex(i.prompt_sha256) ||
        typeof i.anchor !== "string" || !/^[A-Za-z0-9_-]{1,128}$/.test(i.anchor) ||
        typeof i.text !== "string" || !i.text || /<(?:start_of_turn|end_of_turn|bos|eos)>/.test(i.text) ||
        i.permission_reviewed !== true || i.tokenizer_model !== MODEL ||
        i.author_tokenizer_revision !== AUTHOR_TOKENIZER_REVISION ||
        !Number.isSafeInteger(i.author_raw_tokens) || i.author_raw_tokens < 1 ||
        i.author_bos_tokens !== i.author_raw_tokens + 1 || i.author_bos_tokens > MAX_INPUT || Buffer.byteLength(i.text) > MAX_INPUT) return defer("invalid-admission");
    const prompt = rawPrompt(i.text,i.anchor,i.document_version_sha256);
    if (normalizedPromptByteBound(prompt) > MAX_INPUT || i.author_bos_tokens > normalizedPromptByteBound(prompt) ||
        hash(JSON.stringify([i.document_version_sha256,i.anchor,i.text])) !== source ||
        hash(prompt) !== i.prompt_sha256) return defer("digest-mismatch");
    if (!seen.has(source + ":" + i.prompt_sha256)) candidates.push({source_sha256:source,prompt_sha256:i.prompt_sha256});
  }
  return candidates.length ? {status:"CandidateOnly",dispatch:false,candidate:candidates[0]} : defer("no-change");
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  let ledger;
  try { if (process.argv.length === 3) ledger = JSON.parse(readFileSync(process.argv[2],"utf8")); } catch {}
  console.log(JSON.stringify(plan(ADMITTED,ledger)));
}
