# Private offline metadata review CLI

Candidate lane base b962ad86f886ac230d823a8d451657ef9aea5d57. The example requires the source queue module's exact Huế pair + TT130 alias support and read-only VerifiedReaderDocument::corpus_document() accessor; these are separate integration lanes, not included in this example patch.

Run locally without networking:

    cargo run --locked --offline --example source_queue -- /private/receipts.json

Input is a regular file (the path is checked for symlinks before open), maximum 1 MiB, schema_version=1, observed array (maximum 256), optional reviewed_baseline array (maximum 256), each element the existing source_queue::Receipt v1 exact schema. Provider enum supports government_portal, khanh_hoa_gazette, hue_portal. Identical same-date observations coalesce. Unknown fields, malformed URLs/IDs/digests/date, duplicate baseline identities or conflicting same-date observations, stale observations relative to supplied baseline, unsupported sources and mismatched baseline proof fail closed with nonzero exit and no JSON classification output.

This is a read-only private manual-review helper, not discovery or live metadata verification. Existing admitted registry is loaded and validated before comparison. A baseline must be separately obtained and manually reviewed from the exact source and match admitted source identity, original observed portal URL, PDF URL and digest; registry display title, dates, review date and status do not stand in for observed portal metadata. The helper does not authenticate reviewer identity and does not prove caller metadata is currently correct. Any unchanged/changed classification is relative only to caller-supplied baseline receipt. Do not feed self-generated baselines as if they were observations.

An admitted source without a caller-reviewed metadata baseline goes to deferred_reviewed_baseline_missing, never new; review-only observations are not admitted. Two-component bundle NĐ301 is explicitly listed in unsupported_registry; attempts to submit v1 observations/baselines for it return an explicit error because one PDF cannot represent its complete source. This example does not alter existing corpus or bundle review hashes, call provider APIs, schedule work, add data, infer legal status, deploy, or invoke AI.

The output is deterministic JSON to stdout only. Keep it private; inspect manually and run source-specific review separately. An input file with identical observations and baseline derived from one retained source receipt is only a same-evidence dry-run, never a fresh second fetch. Do not publish input/output artifacts or raw portal HTML.

Focused example tests cover strict bounded JSON, admitted-but-no-baseline deferral, exact source proof required, optional consolidation effective date, unchanged and changed metadata from test-only receipts, unknown source review-only classification and explicit bundle refusal. No production changes by this lane.

## Integrated checkpoint (2026-12-30)

Exact module-only lane patch SHA-256 `0ff6edc0ea9d8e025b643e2e9baebbea518b2a4b2ae34ebdb2699302c874e2c1`; exact source module SHA-256 `fd56b95fd2824c8e5393bde5c5202390df9ee2ba58c042b615c3e415fb3863bf`. Original example lane patch SHA-256 `531a97018ac9a18b138736bf1e8844c96a32739f4feba50257a447804fc4344f`; text-only documentation corrections and separate read-only registry accessor integrated. Exact independent policy/CLI review PASS. Rust fmt and clippy all targets PASS; 5 source_queue module tests and 2 example CLI tests PASS. Existing CI workflow unchanged, no scheduler.

Private same-evidence dry-run input SHA-256 `e949c35931276811153f59671a6db87c29a0848000bc038ce908a764743cd5de` assembled from retained exact Huế official HTML fields and approved source PDF hashes, 2026-12-30 observation used on both sides. Result SHA-256 `25251e9ef9b43ce9795be8ceae55b25dfc44326976eadf5ef441520b777b7f75`: 15 registry sources, Huế 45261 and 63048 unchanged relative to identical evidence, NĐ301 explicit deferred_multi_component_receipt_schema_v1. This is NOT a fresh fetch, source change check, admission, or legal status verification. Neither receipt nor raw source record HTML or output is committed publicly. Source registry/data, release ID and existing 15-document preview package unchanged. No external network, billing, inference, schedule, Firebase or Cloudflare change.

Next gate: obtain source-specific allowed access/eligible RSS usage and explicit multi-component receipt contract before any recurring discovery; [permission/rate policy](SOURCE-PERMISSION-RATE-POLICY.md) sets current automatic approved request budget to zero. Do not replay already reviewed 15 sources or falsely infer current status.

Later NĐ301 source-only comparison uses a separate bounded v2 receipt example: [ND301-V2-MANUAL-QUEUE](ND301-V2-MANUAL-QUEUE.md). The v1 input and its explicit multi-component refusal remain unchanged. This does not enable recurring discovery.
