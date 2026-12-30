# First source-bound AI candidate • 2026-12-30 (disabled)
Baseline worker fd440a56; planner integrated at 62cd7b68. Root authorizes
only exact NQ110 Điều 1 (d1), approved publication and third-party AI processing
of plain normative text, no personal data, no PDF/signature/images. Native
Cloudflare model card lists zero data retention. Do not broaden admission.
No deploy or inference. Flags remain disabled; no secret material or new route.

Source official record https://vanban.chinhphu.vn/?docid=215927&pageid=27160
PDF https://datafiles.chinhphu.vn/cpp/files/vbpq/2025/11/nq110cuaubtvqh.pdf
PDF hash a3be08b853f05ce12a0a89ea392ae362b1f71184bb8cd22b05a345b67a6fe44a;
reader document version 098cda19b333ddf6f0ef0a3de52232f1f8dcc5d54ea559eaf76e573c5ebad884;
source hash 9be2e0fc53e46cc81c08e50a44674e48cc4c889eb71aefa9182fbcb0ef55af15;
prompt SHA 0d2b7c62f6014b0313878af37d2e8fc6ce5bc311f24d94240012b2d8e0383c3c.
NQ110 current legal status unknown; draft quotes are evidence, not status/advice.

[Author tokenizer](https://huggingface.co/aisingapore/Gemma-SEA-LION-v4-27B-IT/tree/81dcc29c47397035880e427b9bf9996254788f54)
hash 4667f2089529e8e7657cfb6d1c19910ae71ff5f28aa7ab2ff2763330affad795.
Tokenizers 0.22.1 measured 269 raw, 270 including BOS. Model's author BPE tokenizer
uses byte fallback and normalizes ASCII spaces to UTF-8 metaspace; adds single BOS.
Exact prompt raw 987 bytes; normalized byte upper bound for observed author tokenizer
1232 (includes one known BOS). Source admission hard cap 1500, fixed output max 500.
[Provider native model docs](https://developers.cloudflare.com/workers-ai/models/gemma-sea-lion-v4-27b-it/)
describe raw=true disabling chat template, synchronous chat completion choices/usage,
max_tokens limiting generation. No standard plain response-string alternative on
the documented schema; require one stop completion, structured JSON with anchor
and literal quote, actual positive integer prompt and output usage; prompt must
not exceed computed bound and 1500 cap; output no more than 500. Reject missing or
overflow usage. No fake exact provider pre-count.

[Provider pricing](https://developers.cloudflare.com/workers-ai/platform/pricing/)
31876 input + 50488 output neurons/M; maximum at 1500+500 73.058 (round up 74)
under fixed 160 reservation. Author bound cost 65 (rounded up).
This is a **source-model-derived bound**, not independent proof that undocumented
provider tokenizer/runtime behavior can never add tokens. No invented overhead,
no claim provider revision or BOS behavior confirmed. Account Free hard stop is
a separate documented safety layer; verify actual plan, no paid/billing gateway,
model availability, daily shared usage under 80%, and fresh observed provider
proof immediately before even considering a controlled one-shot activation.
Root observed provider dashboard Free plan and 0/10k; observation expires, cannot
be minted fresh from stale data. Current scope cannot read AI metadata or billing
subscriptions programmatically (403), and restricted billable usage metrics 403.
The source-only patch does not enable flags, schedules, or inference.

Existing quota ledger reserves 160 first, no refund/replay; invalid/unknown
provider response returns Deferred and blocks the day. The exact hash has
lifetime duplicate suppression. After one attempted request, no retries; before
publication independently review quote and claim semantics. Do not interpret mock
tests as provider proof. If stronger proof of absolute per-call provider billing
bound is required, keep disabled until provider confirms runtime tokenization and
billing overhead. No client can choose model, budget, raw prompt, or arbitrary text.

## Independent integration receipt · 30/12/2026

Reintegrated on exact six-document parent c1689a0ad2b382dcb10a126f3e93bee6b3c5483e after the cloud executor restart. Original candidate patch SHA ea57f568eedbd867141998914218d16fc390f2cadc553e60d264699f45c92a0e; source-only changed files are preserved. Independent Node recomputation of Rust's ordered document serialization, exact approved d1 text/PDF digest, version/source/raw prompt hashes, byte bound 987/1232 and `unknown` status passed. Full mock suite 17/17 passed, `git diff --check` passed. Rust paths and workflow unchanged; exact parent Rust push CI already passed; new exact commit CI pending.

Owner selected a **separate Cloudflare account** for the future dedicated `vietlawopen-summary` release. The previous account's disabled bootstrap deployment remains historical and must not be updated or activated. Account identity is kept out of this public repository; operator must independently select the designated account, verify Free plan and available shared usage, build exactly reviewed code with inference disabled, and only then follow the one-shot operational gates. No replication/deployment, plan change, credential, scheduler, external inference, or main merge performed by this source change. No repeat inference attempt.
