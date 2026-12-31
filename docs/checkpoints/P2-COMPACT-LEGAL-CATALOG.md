# P2 · Compact legal reference catalog

Source baseline: `c1c681431ccea211d132127fb4af5f253183eba4`. This checkpoint records **source/build**, not a public deployment. The baseline 7-day Firebase preview remains unchanged. No AI run, provider, source registry or legal-effect decision changed.

- `src/reader_view.rs`: desktop table and narrow-screen cards are the same 15 records, with one internal reader link each. Display approved kind, number, complete title, issuer, evidenced audience(s), issued date, stated effective date and independent current effectiveness (unknown). No invented dates; for the authenticated consolidation record there is no independent effective date. Official attribution, source evidence, historical caveats and full text remain inside the detailed reader. Seven audience routes still work without JavaScript.
- `src/search_view.rs`: shortened search help, labeled query control and concise filter caption. Search remains global across audience groups, with existing kind, issuer and issued-date filters. JavaScript and both index files are byte-identical.
- `tests/catalog_budget.rs`: focused check for one row/internal link per record, distinction between stated and current effect, detailed source links and a complete static catalog within the 20 KiB ceiling.

**Build:** offline focused test passed (1/1); isolated preview-only build produced 27 public assets, 15 documents and the same 450 sections. Homepage 18,824 → **15,593 bytes**; final SHA-256 `99b33a18a41d21bbad25ee06147fd92a45ec576c3ca5070ecd9c9ed66f797493`. External CSS hash/SRI derived from `5d0b5e132facdf59461e5addbbab0c177c9949c7fe7f81ba7cd87215883f409f`. Metadata index 12,288 B (`d7b7e00a13d747aabb5968d423f4012d4786abd0090938733b6e3f1f1cd145d3`), full index 1,289,125 B (`dec184a9cb8e130c1c042309ab0df8f0c57b929f5afe424582bcb0dbb7574010`).

**Visual evidence:** isolated Chrome headless; before is the running c1c6814 Firebase preview, after is the candidate served locally with the preview CSP and verified shared stylesheet. Each viewport had 15 records, seven audience links, zero passive index loads and no page-width overflow. No access to anyone's visible browser window.

| Viewport | First record top, before → after | Page height, before → after |
|---|---:|---:|
| 390×844 | 1341 → 555 px | 9900 → 4455 px |
| 1440×900 | 796 → 566 px | 6016 → 2559 px |

**Screenshot SHA-256**

- after-1440x900.png: 5743ef7346d442919658fbda1b9231f7b296db640627b8c77cf4b949f532e7d6
- after-390x844.png: 44d4a2b387af4bbb8110261ad5665f1d851180a489fbbb0fcca22eea1c194e5a
- before-1440x900.png: 7b83595e23d6cc3c7eb787907df86ced3044faa0ded17680eef7ad6d6dd00494
- before-390x844.png: d24b48ca7b85aaddb18e095a087875686869b23885d37bae617e947d80b908c2

Integrated source: 401c174c8f3c9ae7d2e5f57aa041f3bf78d20997 on parent 060d4f17c0372f3cfd01331d77cd614f7e5ced0d. Integrated offline catalog test 1/1; integrated 27/27 published-file bytes exactly matched the screenshot candidate. Integrated manifest SHA-256: 89ce0e24d214f2a7d27606a9334c8dc5baab287f42faacb37afb4dfd55e6c1f1. No publication performed.
