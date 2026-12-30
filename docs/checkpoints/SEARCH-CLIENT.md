# Client search, reviewed preview

Implementation is a candidate for the preview registry, not a deployment.
The registry supplies release ID and source-admitted (CorpusDocument, route)
pairs to build_client_index; the browser module cannot admit source candidates.
The build emits JSON capped at 4 MiB/256 records, with normalized Vietnamese
tokens, section text and original source metadata. Same-origin fetch of
/search-index.json is the only frontend data request; search queries never go
to the server. Search covers number, title and exact-source body sections,
issuing authority and issue date, not historic legal effect. Results display
unknown status and open the admitted in-site document/section. The JSON and
script must be emitted as separate files, with executable script allowed only
from the same origin. Generic fallback: the static catalog is readable when
JavaScript or the index is unavailable.

Evidence on first approved 02/2025/TT-VPCP: Rust unit test generated 10 independent
reference vectors, all 10 matched in Node including number leading zero,
decomposed and folded Vietnamese, source text and anchor, issuer/date filters,
no results and initial guidance. Five JS guards passed (date, invalid query,
query cap, unsafe route, no executable HTML insertion). Rust clippy -D warnings
and fmt passed. No new dependencies, no external services or model requests.
Node verification:
    VIETLAW_SEARCH_VECTORS=/tmp/vietlaw-search-vectors.json cargo test --locked --offline search_view::tests
    node tests/reader-search.cjs /tmp/vietlaw-search-vectors.json

Remaining: integration and browser-level preview smoke, corpus expansion,
multi-document JS performance and larger sharded index. No claims of full
search phase acceptance.
