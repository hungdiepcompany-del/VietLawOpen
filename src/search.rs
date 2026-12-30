//! Offline Rust reference for searching one reviewed corpus release. Does not publish,
//! infer legal status, or use an external service. Index only from the release owner's
//! immutable allowlist, never from all candidates passing structural validation.
use crate::corpus::{CorpusDocument, Section, hex_hash};
use crate::validity::Status;
use crate::vbpl::valid_date;
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

fn normal(s: &str) -> String {
    s.nfc()
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn fold(s: &str) -> String {
    s.nfd()
        .filter(|&c| !is_combining_mark(c))
        .map(|c| if c == 'đ' { 'd' } else { c })
        .collect()
}
fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric() && !is_combining_mark(c))
        .filter(|w| !w.is_empty())
        .map(normal)
        .collect()
}
fn number(s: &str) -> Option<String> {
    let mut key = normal(s);
    for sep in ['/', '-'] {
        key = key
            .replace(&format!(" {sep}"), &sep.to_string())
            .replace(&format!("{sep} "), &sep.to_string());
    }
    let mut parts = key.split('/');
    let prefix = parts.next()?;
    if prefix.is_empty()
        || !prefix.bytes().all(|c| c.is_ascii_digit())
        || !key.contains('/')
        || !parts.all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-'))
    {
        return None;
    }
    Some(key)
}
#[derive(Debug, Eq, PartialEq)]
pub enum SearchError {
    UnknownRelease,
    WrongAdmission,
    DuplicateDocument,
    InvalidQuery,
    QueryTooLong,
    InvalidDate,
    StaleCursor,
}
/// Empty query and no filters yields guidance rather than the entire collection.
/// Date filters apply to issuance, not current or historic legal effect.
#[derive(Default, Clone, Debug)]
pub struct Query<'a> {
    pub q: &'a str,
    pub kind: &'a str,
    pub issuer: &'a str,
    pub issued_from: Option<&'a str>,
    pub issued_through: Option<&'a str>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct QueryKey {
    kind: String,
    q: String,
    issuer: String,
    from: Option<String>,
    through: Option<String>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cursor {
    release: String,
    key: QueryKey,
    after: String,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Match {
    Number,
    TitlePhrase,
    FoldedTitlePhrase,
    TitleWords,
    SectionWords,
    FiltersOnly,
}
#[derive(Debug)]
pub struct Hit<'a> {
    pub doc_key: &'a str,
    pub version_id: &'a str,
    pub number: &'a str,
    pub title: &'a str,
    pub issuer: &'a str,
    pub issued_on: Option<&'a str>,
    pub source_url: &'a str,
    pub source_pdf: &'a str,
    pub pdf_sha256: &'a str,
    pub anchor: Option<&'a str>,
    pub snippet: &'a str,
    pub matched: Match,
    pub current_status: Status,
}
#[derive(Debug)]
pub struct Page<'a> {
    pub release_id: String,
    pub hits: Vec<Hit<'a>>,
    pub next: Option<Cursor>,
    pub needs_query: bool,
}

#[derive(Default)]
struct Terms {
    exact: BTreeSet<String>,
    folded: BTreeSet<String>,
}
impl Terms {
    fn new(s: &str) -> Self {
        let exact: BTreeSet<_> = words(s).into_iter().collect();
        Self {
            folded: exact.iter().map(|w| fold(w)).collect(),
            exact,
        }
    }
    fn score(&self, q: &Terms) -> Option<usize> {
        q.folded
            .is_subset(&self.folded)
            .then(|| self.exact.intersection(&q.exact).count())
    }
}
struct Row<'a> {
    kind: Option<&'a str>,
    doc: &'a CorpusDocument,
    issuer: String,
    title: Vec<String>,
    title_folded: Vec<String>,
    title_terms: Terms,
    sections: Vec<Terms>,
}
pub struct Index<'a> {
    release: String,
    rows: Vec<Row<'a>>,
    by_number: BTreeMap<String, Vec<usize>>,
    post: BTreeMap<String, BTreeSet<usize>>,
}
/// The release ID must identify the immutable caller-reviewed release. Full-text
/// admission requires the exact (doc_key, CorpusDocument::version_hash()) tuple.
pub fn reviewed_index(
    doc: &crate::real_reader::VerifiedReaderDocument,
) -> Result<Index<'_>, SearchError> {
    let d = &doc.document;
    build_index(
        crate::real_reader::APPROVED_DATA_SHA256,
        [(d, Some(doc.kind.as_str()))],
        &BTreeMap::from([(d.text().doc_key.clone(), d.version_hash().to_owned())]),
    )
}
pub fn reviewed_registry_index(
    docs: &[crate::real_reader::VerifiedReaderDocument],
) -> Result<Index<'_>, SearchError> {
    let allowed = BTreeMap::from_iter(docs.iter().map(|d| {
        (
            d.document.text().doc_key.clone(),
            d.document.version_hash().to_owned(),
        )
    }));
    build_index(
        &crate::real_reader::release_id(),
        docs.iter().map(|d| (&d.document, Some(d.kind.as_str()))),
        &allowed,
    )
}
// Private machinery: unreviewed callers cannot self-admit a structurally valid candidate.
fn build_index<'a>(
    release: &str,
    docs: impl IntoIterator<Item = (&'a CorpusDocument, Option<&'a str>)>,
    allowed: &BTreeMap<String, String>,
) -> Result<Index<'a>, SearchError> {
    if !hex_hash(release) {
        return Err(SearchError::UnknownRelease);
    }
    let mut i = Index {
        release: release.to_owned(),
        rows: vec![],
        by_number: BTreeMap::new(),
        post: BTreeMap::new(),
    };
    let mut seen = BTreeSet::new();
    for (doc, kind) in docs {
        let d = doc.text();
        if !doc.requires_source_review()
            || allowed.get(&d.doc_key).map(String::as_str) != Some(doc.version_hash())
        {
            return Err(SearchError::WrongAdmission);
        }
        if !seen.insert(&d.doc_key) {
            return Err(SearchError::DuplicateDocument);
        }
        let id = i.rows.len();
        if let Some(n) = number(&d.number) {
            i.by_number.entry(n).or_default().push(id)
        }
        let title = words(&d.title);
        let title_terms = Terms::new(&d.title);
        let sections: Vec<_> = d.sections.iter().map(|s| Terms::new(&s.text)).collect();
        for terms in std::iter::once(&title_terms).chain(sections.iter()) {
            for w in &terms.folded {
                i.post.entry(w.clone()).or_default().insert(id);
            }
        }
        i.rows.push(Row {
            kind,
            doc,
            issuer: fold(&normal(&d.issuer)),
            title_folded: title.iter().map(|s| fold(s)).collect(),
            title,
            title_terms,
            sections,
        });
    }
    if seen.len() != allowed.len() {
        return Err(SearchError::WrongAdmission);
    }
    Ok(i)
}

fn text_excerpt<'a>(section: &'a Section, q: &Terms) -> &'a str {
    let s = &section.text;
    let eligible = |c: char| c.is_alphanumeric() || is_combining_mark(c);
    let pos = s
        .split(|c: char| !eligible(c))
        .filter(|w| !w.is_empty())
        .find(|w| q.folded.contains(&fold(&normal(w))))
        .map_or(0, |w| w.as_ptr() as usize - s.as_ptr() as usize);
    let start = s[..pos].char_indices().rev().nth(30).map_or(0, |(n, _)| n);
    let end = s[start..]
        .char_indices()
        .nth(200)
        .map_or(s.len(), |(n, _)| start + n);
    &s[start..end]
}
impl<'a> Index<'a> {
    pub fn search(
        &self,
        query: Query<'_>,
        cursor: Option<&Cursor>,
    ) -> Result<Page<'a>, SearchError> {
        if query.q.chars().count() > 200
            || query.issuer.chars().count() > 200
            || query.kind.chars().count() > 200
        {
            return Err(SearchError::QueryTooLong);
        }
        if [query.issued_from, query.issued_through]
            .into_iter()
            .flatten()
            .any(|d| !valid_date(d))
            || matches!((query.issued_from,query.issued_through),(Some(a),Some(b)) if a>b)
        {
            return Err(SearchError::InvalidDate);
        }
        let key = QueryKey {
            kind: query.kind.to_owned(),
            q: normal(query.q),
            issuer: fold(&normal(query.issuer)),
            from: query.issued_from.map(str::to_owned),
            through: query.issued_through.map(str::to_owned),
        };
        if cursor.is_some_and(|c| c.release != self.release || c.key != key) {
            return Err(SearchError::StaleCursor);
        }
        let n = number(&key.q);
        let tokens = words(&key.q);
        if tokens.len() > 12 {
            return Err(SearchError::QueryTooLong);
        }
        if !key.q.is_empty() && tokens.is_empty() {
            return Err(SearchError::InvalidQuery);
        }
        let needs_query = key.q.is_empty()
            && key.issuer.is_empty()
            && key.kind.is_empty()
            && key.from.is_none()
            && key.through.is_none();
        let mut page = Page {
            release_id: self.release.clone(),
            hits: vec![],
            next: None,
            needs_query,
        };
        if needs_query {
            return Ok(page);
        }
        let ts = Terms::new(&key.q);
        let ft: Vec<_> = tokens.iter().map(|w| fold(w)).collect();
        let candidates: Vec<_> = if let Some(n) = n.as_ref() {
            self.by_number.get(n).cloned().unwrap_or_default()
        } else if !ts.folded.is_empty() {
            let Some(mut lists) = ts
                .folded
                .iter()
                .map(|w| self.post.get(w))
                .collect::<Option<Vec<_>>>()
            else {
                return Ok(page);
            };
            lists.sort_by_key(|l| l.len());
            lists[0]
                .iter()
                .filter(|id| lists[1..].iter().all(|l| l.contains(id)))
                .copied()
                .collect()
        } else {
            (0..self.rows.len()).collect()
        };
        let mut ranked = Vec::new();
        for id in candidates {
            let r = &self.rows[id];
            let d = r.doc.text();
            if (!key.kind.is_empty() && r.kind != Some(key.kind.as_str()))
                || (!key.issuer.is_empty() && key.issuer != r.issuer)
                || query
                    .issued_from
                    .is_some_and(|v| d.issued_on.as_deref().is_none_or(|x| x < v))
                || query
                    .issued_through
                    .is_some_and(|v| d.issued_on.as_deref().is_none_or(|x| x > v))
            {
                continue;
            }
            let (m, score, section) = if n.is_some() {
                (Match::Number, 0, None)
            } else if tokens.is_empty() {
                (Match::FiltersOnly, 0, None)
            } else if let Some(score) = r.title_terms.score(&ts) {
                let m = if r.title.windows(tokens.len()).any(|p| p == tokens) {
                    Match::TitlePhrase
                } else if r.title_folded.windows(ft.len()).any(|p| p == ft) {
                    Match::FoldedTitlePhrase
                } else {
                    Match::TitleWords
                };
                (m, score, None)
            } else if let Some((idx, score)) = r
                .sections
                .iter()
                .enumerate()
                .filter_map(|(j, t)| t.score(&ts).map(|s| (j, s)))
                .max_by_key(|(j, s)| (*s, std::cmp::Reverse(*j)))
            {
                (Match::SectionWords, score, Some(idx))
            } else {
                continue;
            };
            ranked.push((
                m,
                std::cmp::Reverse(score),
                std::cmp::Reverse(d.issued_on.as_deref()),
                d.doc_key.as_str(),
                id,
                section,
            ));
        }
        ranked.sort_unstable();
        let start = if let Some(c) = cursor {
            ranked
                .iter()
                .position(|r| r.3 == c.after)
                .ok_or(SearchError::StaleCursor)?
                + 1
        } else {
            0
        };
        for (m, _, _, _, id, j) in ranked.iter().skip(start).take(20) {
            let doc = self.rows[*id].doc;
            let d = doc.text();
            let sec = j.map(|j| &d.sections[j]);
            let (source_pdf, pdf_sha256) = if let Some(s) = sec {
                doc.section_source(&s.anchor)
            } else if let Some(p) = doc.source_proof() {
                Some((p.signed_pdf_url.as_str(), p.pdf_sha256.as_str()))
            } else {
                doc.source_bundle()
                    .and_then(|b| {
                        b.components
                            .iter()
                            .find(|p| p.component == crate::source_bundle::Component::Main)
                    })
                    .map(|p| (p.exact_url.as_str(), p.pdf_sha256.as_str()))
            }
            .ok_or(SearchError::WrongAdmission)?;
            page.hits.push(Hit {
                doc_key: &d.doc_key,
                version_id: doc.version_hash(),
                number: &d.number,
                title: &d.title,
                issuer: &d.issuer,
                issued_on: d.issued_on.as_deref(),
                source_url: doc.source_url(),
                source_pdf,
                pdf_sha256,
                anchor: sec.map(|s| s.anchor.as_str()),
                snippet: sec.map_or(d.title.as_str(), |s| text_excerpt(s, &ts)),
                matched: *m,
                current_status: Status::Unknown,
            });
        }
        if start + page.hits.len() < ranked.len() {
            page.next = Some(Cursor {
                release: self.release.clone(),
                key,
                after: page.hits.last().expect("nonempty page").doc_key.to_owned(),
            })
        }
        Ok(page)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::real_reader::{APPROVED_DATA_SHA256, load_reviewed};
    use crate::validity::Status;
    fn query(q: &str) -> Query<'_> {
        Query {
            q,
            ..Default::default()
        }
    }
    #[test]
    fn real_reviewed_document_number_and_title() {
        let doc = load_reviewed().unwrap();
        let i = reviewed_index(&doc).unwrap();
        for (term, class) in [
            ("02 /2025/ TT-VPCP", Match::Number),
            ("Công báo điện tử", Match::TitlePhrase),
            ("cong bao dien tu", Match::FoldedTitlePhrase),
            ("hướng dẫn", Match::TitlePhrase),
        ] {
            let page = i.search(query(term), None).unwrap();
            assert_eq!(page.release_id, APPROVED_DATA_SHA256);
            let h = &page.hits[0];
            assert_eq!(h.matched, class);
            assert_eq!(h.doc_key, "chinhphu:215203");
            assert_eq!(h.current_status, Status::Unknown);
            assert_eq!(h.number, "02/2025/TT-VPCP");
        }
        assert!(
            i.search(query("2/2025/TT-VPCP"), None)
                .unwrap()
                .hits
                .is_empty()
        );
    }
    #[test]
    fn section_result_keeps_exact_source() {
        let doc = load_reviewed().unwrap();
        let i = reviewed_index(&doc).unwrap();
        let page = i.search(query("phoi hop xu ly"), None).unwrap();
        let h = &page.hits[0];
        assert_eq!(h.matched, Match::SectionWords);
        let sec = doc
            .document
            .text()
            .sections
            .iter()
            .find(|s| Some(s.anchor.as_str()) == h.anchor)
            .unwrap();
        assert!(sec.text.contains(h.snippet));
        assert!(!h.snippet.is_empty());
        let p = doc.document.source_proof().unwrap();
        assert_eq!(h.source_pdf, p.signed_pdf_url);
        assert_eq!(h.pdf_sha256, p.pdf_sha256);
    }
    #[test]
    fn filters_and_guards() {
        let doc = load_reviewed().unwrap();
        let i = reviewed_index(&doc).unwrap();
        assert!(i.search(query(""), None).unwrap().needs_query);
        let f = Query {
            kind: "",
            q: "",
            issuer: "van phong chinh phu",
            issued_from: Some("2025-09-05"),
            issued_through: Some("2025-09-05"),
        };
        assert_eq!(
            i.search(f.clone(), None).unwrap().hits[0].matched,
            Match::FiltersOnly
        );
        assert!(
            i.search(
                Query {
                    issued_from: None,
                    issued_through: Some("2025-09-04"),
                    ..f.clone()
                },
                None
            )
            .unwrap()
            .hits
            .is_empty()
        );
        assert_eq!(
            i.search(
                Query {
                    issued_from: Some("2025-02-30"),
                    ..f
                },
                None
            )
            .unwrap_err(),
            SearchError::InvalidDate
        );
        assert_eq!(
            i.search(query("///"), None).unwrap_err(),
            SearchError::InvalidQuery
        );
        assert_eq!(
            i.search(query(&"a ".repeat(13)), None).unwrap_err(),
            SearchError::QueryTooLong
        );
        assert!(matches!(
            build_index(
                APPROVED_DATA_SHA256,
                [(&doc.document, None)],
                &BTreeMap::new()
            ),
            Err(SearchError::WrongAdmission)
        ));
    }

    // Local made-up input exercises both search implementations; never a registry entry.
    #[test]
    fn bundle_hits_resolve_component_and_physical_pages() {
        use crate::corpus::{DocumentText, Section};
        use crate::real_reader::sha256 as sha;
        use crate::source_bundle::{
            AnchorProof, Component, ComponentProof, SourceBundle, canonical_section_sha256,
        };
        let sections = ["main", "annex"]
            .map(|k| Section {
                anchor: k.into(),
                label: format!("Test {k}"),
                text: format!("Synthetic {k}"),
            })
            .to_vec();
        let text = DocumentText {
            doc_key: "chinhphu:9999".into(),
            number: "01/SYN".into(),
            title: "Fixture".into(),
            issuer: "Synthetic".into(),
            issued_on: None,
            stated_effective_on: None,
            sections,
        };
        let receipt = b"test receipt";
        let mut bundle = SourceBundle {
            schema_version: 2,
            source_doc_key: text.doc_key.clone(),
            number: text.number.clone(),
            portal_url: "https://vanban.chinhphu.vn/test".into(),
            attribution: "TEST".into(),
            attribution_terms_url: "https://vanban.chinhphu.vn/test-terms".into(),
            reuse_basis_url: "https://datafiles.chinhphu.vn/cpp/files/vbpq/test-rights.pdf".into(),
            provenance_receipt_sha256: sha(receipt),
            components: vec![],
            anchors: vec![],
        };
        for (component, s) in [Component::Main, Component::Annex]
            .into_iter()
            .zip(&text.sections)
        {
            bundle.components.push(ComponentProof {
                component,
                exact_url: format!(
                    "https://datafiles.chinhphu.vn/cpp/files/vbpq/test-{}.pdf",
                    s.anchor
                ),
                pdf_sha256: sha(s.anchor.as_bytes()),
                page_count: 1,
                blank_pages: vec![],
            });
            bundle.anchors.push(AnchorProof {
                anchor: s.anchor.clone(),
                component,
                pages: vec![1],
                section_sha256: canonical_section_sha256(&s.label, &s.text).unwrap(),
            });
        }
        let pin = bundle.version_digest().unwrap();
        let intake =
            |d: DocumentText| CorpusDocument::official_bundle_intake(d, &bundle, &pin, receipt);
        let doc = intake(text.clone()).unwrap();

        let allowed = BTreeMap::from([(text.doc_key.clone(), doc.version_hash().to_owned())]);
        assert!(build_index(&pin, [(&doc, None)], &BTreeMap::new()).is_err());
        let index = build_index(&pin, [(&doc, None)], &allowed).unwrap();
        for (q, j, a) in [
            ("01/SYN", 0, None),
            ("Fixture", 0, None),
            ("main", 0, Some("main")),
            ("annex", 1, Some("annex")),
        ] {
            let page = index.search(query(q), None).unwrap();
            assert_eq!(page.hits.len(), 1);
            let hit = &page.hits[0];
            assert_eq!(
                (hit.anchor, hit.source_pdf, hit.pdf_sha256),
                (
                    a,
                    bundle.components[j].exact_url.as_str(),
                    bundle.components[j].pdf_sha256.as_str()
                )
            );
        }
        let json =
            crate::search_view::build_client_index(&pin, &[(&doc, "/documents/fixture/")]).unwrap();
        let index: serde_json::Value = serde_json::from_str(&json).unwrap();
        let row = &index["rows"][0];
        assert!(row.get("source_pdf").is_none() && row.get("pdf_sha256").is_none());
        assert_eq!(row["source_components"].as_array().unwrap().len(), 2);
        assert_eq!(row["sections"][1]["source_component"], "annex");
        assert_eq!(row["sections"][1]["physical_pages"], serde_json::json!([1]));
        assert_eq!(
            row["sections"][1]["pdf_sha256"],
            bundle.components[1].pdf_sha256
        );
    }
}
