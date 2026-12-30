# NĐ 301/2026/NĐ-CP: offline replay of a reviewed two-PDF bundle

The v1 manual queue accepts one PDF per record; it cannot compare NĐ 301 as if the main document alone were the complete version. Use the separate v2 example for this already-reviewed bundle:

```sh
cargo run --locked --offline --example source_bundle_queue -- /private/nd301-comparison.json
```

Supply a bounded local JSON comparison with `schema_version: 2`, `reviewed_baseline` and `observed`. The baseline must agree with the built-in reviewed record, not merely with the other input. Each side names the document and exact official record, bundle version, attribution and rights references, provenance digest, observation date and two ordered components with role, exact URL and PDF digest. Compare only within that source-specific scope. A missing component or unsupported scope is **not** proof of a change; a different digest is **not** permission to ingest a replacement. No network, scheduler, PDF parsing, new source admission, status decision, AI or reader publication is part of this example.

## Evidence used to make the positive fixture

At source commit `9d1ccef9b74a91e6d0276c195f619c2b5eacf847`:

| Pin | SHA-256 |
|---|---|
| Approved normalized JSON: `data/approved/nd-301-2026-nd-cp.json` | `24b5ce9d6977694e74c2e3163582c85be4f6a0505e0e571eb0f5489fe3e80cec` |
| Historical review: `data/evidence/nd301-provenance-review.json` | `e75101bfdb605d4b08e99c90abf32b31d3ed8920c155233be463cbcfe6bc23e4` |
| Ordered v2 source-bundle version (not a PDF hash) | `df3a13b3a9b55725856988cf2f460fc9d2629f25f2b4a2010cab2305e19b6cbf` |
| [Main PDF](https://datafiles.chinhphu.vn/cpp/files/vbpq/2026/7/301_2026_nd-cp_30072026_3-signed.signed.pdf), 16 pages / 22 anchors | `ad5cf70c3cd44eab9da8e15405f68c7f9e8444b3071b27d640762f0a17006734` |
| [Annex PDF](https://datafiles.chinhphu.vn/cpp/files/vbpq/2026/7/301_2026_nd-cp_30072026_5-signed.pdf), 10 pages / 10 anchors | `f986ea3b4eba555a1adc548bfe408f00f82aef27327993fa91b4829fa210d76e` |
| Private same-evidence replay input, 2,585 UTF-8 bytes | `d0bbd5ec9eba5c67f3af1a2257ac3c4b9c987952bca540dd8c2ee636a8f89416` |

Both inputs in the positive fixture intentionally replay the **same** approved evidence. Their `observed_on` value is the retained provenance `reviewed_on` date, **2026-12-30**. It is not a new observation of the live portal. The independent check reproduced the manifest pin from the source-bundle v2 domain and exact typed ordered JSON; it compared both PDF digests and page counts to the separate historical receipt. No PDF or article text is included in the fixture. The provenance receipt predates admission: leave its historical candidate marker untouched. The later decision is recorded in the approved JSON and `docs/checkpoints/ND301-ELEVEN-BUNDLE-READER.md`.

**Source:** [official record chinhphu:219043](https://vanban.chinhphu.vn/?classid=1&docid=219043&pageid=27160&typegroupid=4). Nguồn: Cục Thông tin và Truyền thông Chính phủ (www.chinhphu.vn). Retain the exact record attribution and [reviewed reuse basis](https://datafiles.chinhphu.vn/cpp/files/vbpq/2026/10/160-vbhn-vpqh.signed.pdf#page=14). This covers only the already-admitted bare normative text and blank forms. It is not a general permission to scrape a domain. Same evidence means neither unchanged legal effect nor proof that the portal still serves those bytes; current legal status remains unknown.

## Integrated result (2026-12-30)

Separate historical corpus version SHA-256 `a7988bb397c84e9cc3100c91d9b6d0d7aacc3e5d86c5abf52ac64d3372d99f02` also independently recomputed from the exact typed document and trusted bundle pin; reject metadata-forged CorpusDocument even with structurally matching source bundle. Baseline must be complete and match historical review date 2026-12-30, exact component roles/URLs/hashes and all reviewed identity, attribution, rights, provenance and bundle pins. Caller observations may assert later dates and changed component digests without acquiring rights or approving replacements. Missing reviewed baseline or either component/its digest defers; partial observation reports missing and separately observed differences without saying unchanged. Reversed/duplicate roles, unknown scope/URL, malformed digest/date, and forged baseline fail closed. The report explicitly states caller-asserted offline comparison, no fetch/admission/legal-status conclusion.

- Independent comparator patch SHA-256 `d2307687e91f8dddaacc2b784f1006826af633288909133a6bd5de10aa1afbe3`, module content `0246449fe6d6f6a874a4db5b0287638b917c94d285f645a3e187cec659e11bb6`; separate CLI patch `5f2ac89cffbd64a02128788e5fb5605d1cb95f95a10da4c9e2f52fc1b99332ce`, CLI content `fc33a3aee5db784b39c9b51de641c2899d18fe508b0e83990cb7bf7ca44bca30`. Independent code review PASS with baseline date/report basis corrections incorporated.
- Official checksum-verified Rust 1.101.0, locked offline: integrated fmt/clippy all targets PASS, two focused independent module tests PASS, one bounded example test PASS; six independent CLI invalid input cases (no input, two inputs, directory, symlink, oversized, malformed JSON) refused nonzero with no stdout. No automatic network access, input write, or source mutation.
- Actual private same-evidence dry-run of exact fixture above: final integrated report SHA-256 `52e7850bf5ca833160d5ad6dc232b9f921a0e4b615caa46eed682ebcd79b65be`, disposition unchanged relative to same retained historical evidence only, zero changed or missing components. No new PDF fetch or current status claim. Private fixture/output archived separately; not committed.
- Prior 15-document registry/450 sections, corpus data, all reader/search files, v1 queue, existing CI workflow, Worker and previously prepared preview artifacts unchanged. No main/PR update, external provider mutation, ID or credential handling, paid activity, hosted deployment, inference or schedule. This is the separate v2 manual compare capability, not a general parser/collector. Future recurring discovery requires explicit source access/rights and reviewed metadata method; no automatic requests are authorized.
