# Reviewed-document search: Rust reference only

Integration parent: work/phase-ai-worker-bootstrap, 85ba1a69 (first real reader).
This extends that reader, not the live preview. No deploy, Worker calls, external fetch,
new corpus files or inferred legal validity. No new crate dependencies.

- src/search.rs: an offline inverted token/number index, accent-preserving and
  folded Vietnamese title ranking, exact issuing authority and inclusive issue-date
  filters, section-level full-text hits with verbatim excerpt and source anchor, PDF
  digest and links. Body terms must all occur in the same section. No full-text
  synthesis. Statements of effect are not inferred from an issue or effective date.
- The public constructor accepts only VerifiedReaderDocument via the reviewed reader;
  the release ID is the exact source bundle digest. There is no public raw-candidate
  or filesystem-based admission API. The supported public release has one document.
- Verified offline: cargo test --locked --offline (including 3 focused real-document
  search tests), cargo clippy --locked --offline --all-targets -- -D warnings,
  cargo fmt --check. Input: actual 02/2025/TT-VPCP. Checks cover number with leading
  zero, decomposed Vietnamese, unaccented title/issuer, date bounds, unaltered
  section excerpt and PDF provenance, rejection of an unapproved version and
  explicit unknown current legal status.
- Not completed here: public UI/search shards, browser parity, measured multi-document
  performance, historical/status/type filters or admitting another source. These
  are separate tasks; do not mark the full search phase complete from this patch.
