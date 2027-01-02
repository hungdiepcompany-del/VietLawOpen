# MOJ search metadata — CandidateOnly

Base: `work/p5-reviewed-section-renderer` at `4934246052a512fe95ff1758aa958b84ca30dc34`.
Stage: source-only, synthetic fixture; focused Rust test PASS.

## Evidence and scope

- [Decision 2397/QĐ-BTP](https://nhatrang.khanhhoa.gov.vn/VanBan/Download/12).
- [Citizen technical guide, signed PDF](https://cdn.haiphong.gov.vn/gov-hpg/5889/tintuc/2026/12/tai-lieu-ket-noi-csdlqgvpl-cho-nguoi-dan.signed639331195429753282.pdf), pp. 6–7 (High inspected). Search is documented as POST `/api/v1/qtdc/public/doc/all`, Bearer. There is no verified base URI, credential, live response, pagination base, date wire format, or source rate policy here.
- Guide p.7 requires envelope success (bool), statusCode (int), message/messageCode/debugMessage (strings); optional data with total/pageNumber/pageSize (int) and items. Item metadata is optional. This decoder checks the envelope, discards text messages, holds if page/items not available. statusCode remains raw, not presumed HTTP code.
- Local identity for CandidateOnly requires nonempty id/docNum/title/agencyName. Missing provider-optional identity yields HeldIncomplete. Preserve raw docType strings, separate sourceDocumentId, bounded date strings and integer page metadata without inferring conventions. Do not emit document_url, docAbs, related URLs, provider effStatus or debug fields. A CandidateOnly result always reports Unverified. Duplicate ids or malformed selected metadata hold; no implicit source grant.
- 1 MiB input and 256 item bounds are local constraints, not published provider quotas. Strict JSON parsing rejects duplicate keys. No new dependency and no change to existing normalized synthetic validation.
- No transport, credentials, new source policy, persistent storage, legal-effectivity calculation, fulltext/XML parser, AI, deployment or corpus import. No existing data modified. No third-party corpus adapter.

## Verification

Focused synthetic `cargo test --locked --offline --lib moj_search_candidate::tests::moj_metadata_stays_candidate_only -- --exact` (one build job) on 2027-01-02: PASS, 1 passed, 0 failed, 48 filtered, compile 21.43s, process exit 0. Covers successful untrusted observation, missing identity hold, duplicate IDs/keys, absent mandatory envelope fields, unsuccessful provider flag. Preflight free RAM 23,265 MiB, commit headroom 20,597 MiB; no competing compiler/Qwen process. High independently reviewed source read-only. No provider input or actual API call. No full QA suite or deployment attempted.
