# P3 — Hanoi publisher route pinned; anonymous trial rejected — 2027-01-02

**Status:** ISSUED_ENDPOINT_CONFIRMED / ANONYMOUS_TRIAL_CONSUMED_HTTP_401 / AUTHENTICATED_SOURCE_HOLD. Predecessor [custody checkpoint](P3-HANOI-PUBLISHER-CUSTODY-20270102.md). No source admitted, no AI or production release.

## Actual nonsecret publisher evidence

- Owner opened the official issued-key email. Restricted read-only observation confirmed publisher sender domain `hanoi.gov.vn`, exact dataset (45b767b6-eaba-450a-aae6-0077c11a2a84, dlm31_the_che_van_ban), expiry 02/01/2028, and actual delivered API link.
- Exact nonsecret HTTPS request route: `data.hanoi.gov.vn/cobra-service-data-product-server/api/dataproduct/portal-clients/retrieve-data/45b767b6-eaba-450a-aae6-0077c11a2a84`. Observed delivered default query `page=0&size=20`; no secret parameter, fragment, user info or explicit port. No proof of supported `size=1`, field projection, metadata-only response or numeric provider quota. No email contents, user address, API key, or private account ID saved.
- The actual email's official guide link https://data.hanoi.gov.vn/data-portal/open/connect resolves to https://data.hanoi.gov.vn/connect. Public overview says a no-key API trial is possible in general, with issued key recommended for production/higher limits. https://data.hanoi.gov.vn/connect/usage documents cURL's ordinary GET with `X-Api-Key` header; no actual key is in the docs. No exact pricing schedule, numeric rate/quota, dataset-specific Open Declaration or metadata projection was established.
- Positive statutory basis: official consolidated Law on Electronic Transactions 185/2026/VBHN-LQ-VPQH, Art. 43(1)-(5), printed p.21: https://datafiles.chinhphu.vn/cpp/files/vbpq/2026/12/185-vbhn-vpqh.signed.pdf#page=21 ; original Law 20/2023/QH15, same provision: https://vbpl.vn/FileData/TW/Lists/vbpq/Attachments/165913/VanBanGoc_luat20-2023-qh15..pdf#page=23 . State open data is free and generally reusable, including in commercial/noncommercial products, subject to other legal restrictions and attribution. Official NĐ194/2025 Art.26-28 still requires provider-specific Open Declaration and privacy/safety. This supports ordinary no-cost open-data use, not blanket permission for a high-limit key tier, opaque fields, bulk fulltext, cloud AI or unlimited requests. Key was issued without a payment control observed; absence of a charge control does not prove specific API tier terms.

## One actual ordinary public trial — terminal no-retry receipt

- Authorized supervised unauthenticated trial only, exact delivered default GET, no key/token/cookie/default credentials, no auto redirects, no retries, 4,194,304-byte response cap and 15,000 ms total boundary.
- Start UTC 2027-01-02T15:13:54.9013534Z; end UTC 2027-01-02T15:13:55.1234835Z. One attempt sent. HTTP **401**. No error body read (0 bytes), no content hash, no JSON/metadata rows acquired. No raw response retained. Result `non_200_hold_no_retry`.
- This exact endpoint requires authentication despite the portal's generic ordinary no-key guide. No repeat anonymous request, no alternate path/IP, no retry or error-body access. Existing owner key was not used or enrolled. A later authenticated trial is a separate decision, only after verifying applicable terms, scope, cost/rate and bounded request contract; no claim that key succeeds.

## Actual source pin update

- `worker/tools/hanoi-publisher-private-custody.ps1` worktree SHA-256 `66915007001ce322ec6d1f01ec45f345b5dd4bbeecb9a6e19243609d3b0fb716`. Pin exact delivered host/path independently of future approval; approved PublicPath must match this constant. Custody-only input accepts exact base URI or exact observed default query; all other paths/query/ports/user-info/fragments rejected. Do not interpret observed query as authorized request/projection.
- Medium's offline parse/default-HOLD + focused AST-isolated endpoint contract: accepted two exact inputs; rejected undocumented size=1, fragment, explicit :443, user-info and appended path. High reviewed diff. `$approved = $null` remains; real enrollment/dispatch remain disabled. No key, email, API write, production or AI.
- Next real work: obtain the dataset Open Declaration and exact authenticated access terms/rate/cost plus evidence of a metadata-only/bounded query or publisher-approved ephemeral local filter. Pin those rights/contract in reviewed source, then owner-private DPAPI enrollment. Separate one authenticated read + candidate only, independently verify authoritative doc record, then separately decide source admission and AI rights. No duplicate registration/email or anonymous trial.

Production source allowlist/budgets, Worker/AI, controller and legal corpus unchanged.
