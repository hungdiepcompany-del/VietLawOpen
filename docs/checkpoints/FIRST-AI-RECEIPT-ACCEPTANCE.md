# First AI receipt acceptance (offline, disabled), 2026-12-30
Baseline 0d6929a267d0bd5b8a6f71c77ddf84135eced3ae. This does not call a
model, enable a Worker, add a reviewed summary or change the reader. The only
permitted document/version and section is NQ110 d1; source, prompt and model are
pinned to the immutable Worker admission. Source hard bound 1232 and output 500;
actual usage must be positive, bounded, and cost <= reserved 160. Worker
`provider_receipt_id` is the local durable reservation/prompt hash, not proof of
a Cloudflare-signed response or a global provider request identifier.

## Procedure once a real draft exists
1. Controller retains the authenticated actual Worker response as exact bytes in
   private evidence; verify one dispatch from the expected released version,
   provider/model, Free plan and receipt/usage envelope. Hash exact bytes,
   including line endings. Keep a capture evidence artifact with version,
   request and time metadata, response digest, outcome and provenance; do not
   store Bearers/tokens or raw headers. A hash does not prove authenticity.
2. Independent reviewer checks **every** bullet's exact quote in NQ110 d1 and
   meaning against the full article, including amount, unit, period, qualifiers,
   conditions and actor/scope. Reject rather than amend model output silently.
   Reject a current legal-validity conclusion, new interpretation, individual
   advice, or unsupported claim. Current legal status remains unknown.
3. Create review JSON with the following required keys (no extra keys):
   - schema_version (1), receipt_sha256 (sha256 of exact Worker receipt bytes),
     source_sha256, prompt_sha256, document_version_sha256, anchor,
     provider_receipt_id (match receipt), capture_evidence_sha256 (hash of
     independently retained authenticated capture evidence).
   - receipt_origin = authenticated-worker-response-recorded; worker_version
     = observed deployed UUID, reviewer = real review identity, reviewed_on =
     YYYY-MM-DD, current_legal_status = unknown, semantic_verdict = accepted.
   - bullets array, ordered exactly like the receipt: each item contains index
     (0-based), bullet_sha256 (SHA256 of UTF-8 serde_json/JSON compact array
     [text,anchor,exact_supporting_quote]), meaning_supported_by_quote_and_section,
     preserves_qualifications_numbers_and_scope, no_current_status_claim_or_legal_advice.
     All three actual judgments must be true. These are independent review
     attestations, not an automated test of truth.
4. A trusted release controller independently compares that artifact and capture,
   pins the **exact SHA256 review JSON** in an immutable source-controlled
   allowlist, then calls reviewed_summary::accept_pinned(doc, receipt_bytes,
   review_bytes, trusted_pin). Never derive trusted_pin from an untrusted
   submitted review or accept it from an HTTP caller. This function validates
   binding; it cannot authenticate a provider response or assess prose semantics.
   No production pin, receipt, or reviewer artifact exists in this patch.
5. Renderer may consume only a returned ReviewedSectionSummary for the exact
   document version and anchor. Label it reviewed summary of that section's
   historical text, give supporting quotations, reviewer date and the unknown
   legal status warning. Escape all text. Do not imply whole-document coverage
   or current law. Missing/invalid/mismatched receipt, source, review or pin
   remains "Chưa có tóm tắt AI được kiểm chứng". Do not retry inference merely
   because content was rejected.
