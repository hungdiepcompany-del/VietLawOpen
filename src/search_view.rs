//! Static, source-bounded browser search. This module is not an intake gate;
//! the caller must pass documents admitted by the reviewed reader registry.
use crate::corpus::{CorpusDocument, hex_hash};
use serde_json::json;
use std::collections::BTreeSet;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub const SEARCH_SCRIPT: &str = include_str!("reader_search.js");
const LIMIT: usize = 4 * 1024 * 1024;
#[derive(Debug, PartialEq, Eq)]
pub enum SearchViewError {
    Admission,
    Duplicate,
    TooLarge,
}
fn valid_route(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("/documents/") else {
        return false;
    };
    let slug = rest
        .strip_suffix("/index.html")
        .or_else(|| rest.strip_suffix('/'));
    slug.is_some_and(|v| {
        !v.is_empty()
            && v.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    })
}
fn normal(s: &str) -> String {
    s.nfc()
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric() && !is_combining_mark(c))
        .filter(|w| !w.is_empty())
        .map(normal)
        .collect()
}
fn fold(s: &str) -> String {
    s.nfd()
        .filter(|&c| !is_combining_mark(c))
        .map(|c| if c == 'đ' { 'd' } else { c })
        .collect()
}
fn tokens(s: &str) -> serde_json::Value {
    let exact = words(s);
    let folded: Vec<_> = exact.iter().map(|w| fold(w)).collect();
    json!({"exact": exact,"folded":folded})
}
/// Registry must have already verified each document against an immutable allowlist.
#[cfg(test)]
pub(crate) fn build_client_index(
    release_id: &str,
    docs: &[(&CorpusDocument, &str)],
) -> Result<String, SearchViewError> {
    let rows: Vec<_> = docs.iter().map(|&(d, r)| (d, r, None)).collect();
    build_rows(release_id, &rows)
}

pub(crate) fn build_registry_client_index(
    release_id: &str,
    docs: &[crate::real_reader::VerifiedReaderDocument],
) -> Result<String, SearchViewError> {
    let rows: Vec<_> = docs
        .iter()
        .map(|d| (&d.document, d.route.as_str(), Some(d.kind.as_str())))
        .collect();
    build_rows(release_id, &rows)
}

fn build_rows(
    release_id: &str,
    docs: &[(&CorpusDocument, &str, Option<&str>)],
) -> Result<String, SearchViewError> {
    if !hex_hash(release_id) || docs.is_empty() || docs.len() > 256 {
        return Err(SearchViewError::Admission);
    }
    let mut seen = BTreeSet::new();
    let mut routes = BTreeSet::new();
    let mut rows = vec![];
    for (doc, route, kind) in docs {
        if !valid_route(route) {
            return Err(SearchViewError::Admission);
        }
        let d = doc.text();
        if !seen.insert(&d.doc_key) || !routes.insert(*route) {
            return Err(SearchViewError::Duplicate);
        }
        let mut sections: Vec<_> = d
            .sections
            .iter()
            .map(|s| json!({"anchor":s.anchor,"text":s.text,"terms":tokens(&s.text)}))
            .collect();
        let mut row = json!({"kind":kind,"doc_key":d.doc_key,"version_id":doc.version_hash(),"number":d.number,"title":d.title,"title_terms":tokens(&d.title),"issuer":d.issuer,"issuer_folded":fold(&normal(&d.issuer)),"issued_on":d.issued_on,"route":route,"source_url":doc.source_url(),"current_status":"unknown"});
        if let Some(p) = doc.source_proof() {
            row["source_pdf"] = json!(p.signed_pdf_url);
            row["pdf_sha256"] = json!(p.pdf_sha256);
        } else if let Some(b) = doc.source_bundle() {
            row["source_components"] = json!(b.components.iter().map(|p|
                json!({"component":p.component,"source_pdf":p.exact_url,"pdf_sha256":p.pdf_sha256,"page_count":p.page_count})
            ).collect::<Vec<_>>());
            if b.anchors.len() != sections.len() {
                return Err(SearchViewError::Admission);
            }
            for ((section, text), proof) in sections.iter_mut().zip(&d.sections).zip(&b.anchors) {
                if text.anchor != proof.anchor {
                    return Err(SearchViewError::Admission);
                }
                let (url, sha) = doc
                    .section_source(&text.anchor)
                    .ok_or(SearchViewError::Admission)?;
                section["source_component"] = json!(proof.component);
                section["source_pdf"] = json!(url);
                section["pdf_sha256"] = json!(sha);
                section["physical_pages"] = json!(proof.pages);
            }
        } else {
            return Err(SearchViewError::Admission);
        }
        row["sections"] = json!(sections);
        rows.push(row);
    }
    let output = json!({"schema_version":2,"release_id":release_id,"rows":rows}).to_string();
    if output.len() > LIMIT {
        return Err(SearchViewError::TooLarge);
    }
    Ok(output)
}
/// Derive the metadata-only companion from the exact same admitted rows.
pub(crate) fn build_metadata_index(full: &str) -> Result<String, SearchViewError> {
    let mut metadata: serde_json::Value =
        serde_json::from_str(full).map_err(|_| SearchViewError::Admission)?;
    metadata["schema_version"] = json!(1);
    metadata["index_kind"] = json!("metadata");
    for row in metadata["rows"]
        .as_array_mut()
        .ok_or(SearchViewError::Admission)?
    {
        let obj = row.as_object_mut().ok_or(SearchViewError::Admission)?;
        obj.remove("sections").ok_or(SearchViewError::Admission)?;
        obj.remove("title_terms")
            .ok_or(SearchViewError::Admission)?;
    }
    let output = metadata.to_string();
    if output.len() > 128 * 1024 {
        return Err(SearchViewError::TooLarge);
    }
    Ok(output)
}
pub fn render_search(
    release_id: &str,
    index_sha: &str,
    metadata_sha: &str,
    total: usize,
) -> String {
    let h = r#"<section class="panel" aria-labelledby="doc-search-heading"><h2 id="doc-search-heading">Tìm văn bản</h2><p id="doc-search-help">Tìm trong cả __TOTAL__ văn bản đã đối chiếu nguồn, không chỉ nhóm đang mở. Gõ tiếng Việt có hoặc không dấu, hoặc số hiệu đầy đủ.</p><form id="doc-search" role="search" aria-describedby="doc-search-help" data-release="__RELEASE__" data-index-sha="__INDEX_SHA__" data-metadata-sha="__METADATA_SHA__"><fieldset disabled id="doc-search-controls"><div class="search-main"><div class="search-field"><label for="doc-search-q">Từ khóa hoặc số hiệu</label><input id="doc-search-q" type="search" maxlength="200" autocomplete="off"></div><button type="submit">Tìm văn bản</button></div><details class="search-options"><summary>Bộ lọc theo loại văn bản, cơ quan và ngày ban hành</summary><p class="small">Ngày lọc là ngày ban hành, không phải ngày hiệu lực.</p><div class="search-filters"><div class="search-field"><label for="doc-search-kind">Loại văn bản</label><select id="doc-search-kind"><option value="">Tất cả loại văn bản</option></select></div><div class="search-field"><label for="doc-search-issuer">Cơ quan ban hành (tên đầy đủ)</label><input id="doc-search-issuer" maxlength="200" autocomplete="off"></div><div class="search-field"><label for="doc-search-from">Từ ngày ban hành</label><input id="doc-search-from" type="date"></div><div class="search-field"><label for="doc-search-through">Đến ngày ban hành</label><input id="doc-search-through" type="date"></div></div></details></fieldset></form><noscript><p>Tra cứu cần JavaScript. Bạn vẫn có thể đọc toàn bộ danh mục văn bản bên dưới.</p></noscript><p id="doc-search-status" role="status" aria-live="polite"></p><ol id="doc-search-results"></ol><button id="doc-search-more" type="button" hidden>Xem thêm kết quả</button><script src="/reader-search.js" defer></script></section>"#;
    // Only exact SHA-256 IDs from the newly generated immutable release.
    let release = if hex_hash(release_id) { release_id } else { "" };
    let hash = if hex_hash(index_sha) { index_sha } else { "" };
    h.replace("__RELEASE__", release)
        .replace("__INDEX_SHA__", hash)
        .replace(
            "__METADATA_SHA__",
            if hex_hash(metadata_sha) {
                metadata_sha
            } else {
                ""
            },
        )
        .replace("__TOTAL__", &total.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        real_reader::{APPROVED_DATA_SHA256, load_reviewed},
        search::{Query, reviewed_index},
    };
    #[test]
    fn reviewed_index_route_and_reference_vectors() {
        let d = load_reviewed().unwrap();
        let docs = [(&d.document, "/documents/tt-02-2025-tt-vpcp/")];
        let index =
            build_registry_client_index(APPROVED_DATA_SHA256, std::slice::from_ref(&d)).unwrap();
        assert!(
            build_client_index(APPROVED_DATA_SHA256, &[(&d.document, "//example.invalid/")])
                .is_err()
        );
        assert!(build_client_index(APPROVED_DATA_SHA256, &[docs[0], docs[0]]).is_err());
        let hash = crate::real_reader::sha256(index.as_bytes());
        let html = render_search(APPROVED_DATA_SHA256, &hash, &hash, 1);
        assert!(html.contains("Tìm trong cả 1 văn bản"));
        assert!(
            html.contains("aria-live=\"polite\"")
                && html.contains("<details class=\"search-options\">")
        );
        assert!(html.contains(&format!("data-release=\"{}\"", APPROVED_DATA_SHA256)));
        assert!(html.contains(&format!("data-index-sha=\"{hash}\"")));
        assert!(render_search("<script>", "bad", "bad", 0).contains("data-release=\"\""));
        let i = reviewed_index(&d).unwrap();
        let cases = [
            Query {
                q: "02 /2025/ TT-VPCP",
                ..Default::default()
            },
            Query {
                q: "2/2025/TT-VPCP",
                ..Default::default()
            },
            Query {
                q: "hướng dẫn",
                ..Default::default()
            },
            Query {
                q: "Công báo điện tử",
                ..Default::default()
            },
            Query {
                q: "cong bao dien tu",
                ..Default::default()
            },
            Query {
                q: "phoi hop xu ly",
                ..Default::default()
            },
            Query {
                q: "khongcochuoinay",
                ..Default::default()
            },
            Query {
                issuer: "van phong chinh phu",
                issued_from: Some("2025-09-05"),
                issued_through: Some("2025-09-05"),
                ..Default::default()
            },
            Query {
                issued_through: Some("2025-09-04"),
                ..Default::default()
            },
            Query::default(),
        ];
        let expected:Vec<_>=cases.iter().map(|q|{
            let result=i.search(q.clone(),None).unwrap();
            json!({"filters":{"kind":q.kind,"q":q.q,"issuer":q.issuer,"from":q.issued_from,"through":q.issued_through},"guidance":result.needs_query,"hits":result.hits.iter().map(|h|json!({"doc_key":h.doc_key,"rank":h.matched as u8,"anchor":h.anchor,"snippet":h.snippet,"current_status":"unknown"})).collect::<Vec<_>>()})
        }).collect();
        if let Some(path) = std::env::var_os("VIETLAW_SEARCH_VECTORS") {
            std::fs::write(path,json!({"index":serde_json::from_str::<serde_json::Value>(&index).unwrap(),"cases":expected}).to_string()).unwrap();
        }
    }
    #[test]
    fn fifteen_source_reference_parity_vectors() {
        let docs = crate::real_reader::load_registry().unwrap();
        let index = build_registry_client_index(&crate::real_reader::release_id(), &docs).unwrap();
        let i = crate::search::reviewed_registry_index(&docs).unwrap();
        let only = Query {
            kind: "Văn bản hợp nhất",
            ..Default::default()
        };
        let hits = i.search(only.clone(), None).unwrap().hits;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].number, "121/VBHN-VPQH");
        let miss = Query {
            kind: "Luật",
            q: "121/VBHN-VPQH",
            ..Default::default()
        };
        assert!(i.search(miss.clone(), None).unwrap().hits.is_empty());
        let cases = [
            Query {
                q: "110/2025/UBTVQH15",
                ..Default::default()
            },
            Query {
                q: "43/2024/QH15",
                ..Default::default()
            },
            Query {
                q: "76/2024/NĐ-CP",
                ..Default::default()
            },
            Query {
                q: "02/2025/TT-VPCP",
                ..Default::default()
            },
            Query {
                q: "25/2025/TT-BNV",
                ..Default::default()
            },
            Query {
                q: "204/2025/QH15",
                ..Default::default()
            },
            Query {
                q: "37/2026/TT-BNV",
                ..Default::default()
            },
            Query {
                q: "03/2026/NQ-HĐND",
                ..Default::default()
            },
            Query {
                q: "hop dong lao dong",
                ..Default::default()
            },
            Query {
                q: "le phi dang ky kinh doanh",
                ..Default::default()
            },
            Query {
                q: "47/2019/TT-BTC",
                ..Default::default()
            },
            Query {
                q: "phi cung cap thong tin doanh nghiep",
                ..Default::default()
            },
            Query {
                q: "le phi dang ky doanh nghiep",
                ..Default::default()
            },
            Query {
                q: "130/2017/TT-BTC",
                ..Default::default()
            },
            Query {
                q: "mien le phi dang ky doanh nghiep",
                ..Default::default()
            },
            Query {
                q: "301/2026/NĐ-CP",
                ..Default::default()
            },
            Query {
                q: "khai sinh",
                ..Default::default()
            },
            Query {
                q: "quan he voi nguoi duoc khai sinh",
                ..Default::default()
            },
            Query {
                q: "ho chu dem ten nguoi yeu cau",
                ..Default::default()
            },
            Query {
                q: "thoi diem ket thuc bac hoc pho thong",
                ..Default::default()
            },
            Query {
                q: "121/VBHN-VPQH",
                ..Default::default()
            },
            Query {
                q: "toa an nhan dan khu vuc",
                ..Default::default()
            },
            Query {
                q: "toa an nhan dan cap huyen",
                ..Default::default()
            },
            Query {
                q: "52/2014/QH13",
                ..Default::default()
            },
            Query {
                q: "dieu kien ket hon",
                ..Default::default()
            },
            Query {
                q: "dang ky ket hon",
                ..Default::default()
            },
            Query {
                q: "khong bi mat nang luc hanh vi dan su nam nu",
                ..Default::default()
            },
            Query {
                q: "21/2024/NQ-HĐND",
                ..Default::default()
            },
            Query {
                q: "35/2026/NQ-HĐND",
                ..Default::default()
            },
            Query {
                q: "le phi cap giay phep xay dung",
                ..Default::default()
            },
            Query {
                q: "nha o rieng le",
                ..Default::default()
            },
            Query {
                q: "tai nan lao dong benh nghe nghiep",
                ..Default::default()
            },
            Query {
                q: "giam thue gia tri gia tang",
                ..Default::default()
            },
            Query {
                q: "giam tru gia canh",
                ..Default::default()
            },
            Query {
                q: "dat dai",
                ..Default::default()
            },
            Query {
                q: "tro giup xa hoi",
                ..Default::default()
            },
            Query {
                q: "người phụ thuộc",
                ..Default::default()
            },
            Query {
                q: "cong bao dien tu",
                ..Default::default()
            },
            Query {
                issued_from: Some("2025-01-01"),
                ..Default::default()
            },
            Query {
                issuer: "quoc hoi",
                issued_through: Some("2024-12-31"),
                ..Default::default()
            },
            Query {
                q: "zzzkhongcotimthay",
                ..Default::default()
            },
            only,
            miss,
            Query::default(),
        ];
        let expected:Vec<_>=cases.iter().map(|q|{
            let result=i.search(q.clone(),None).unwrap();
            json!({"filters":{"kind":q.kind,"q":q.q,"issuer":q.issuer,"from":q.issued_from,"through":q.issued_through},"guidance":result.needs_query,"hits":result.hits.iter().map(|h|json!({"doc_key":h.doc_key,"rank":h.matched as u8,"anchor":h.anchor,"snippet":h.snippet,"current_status":"unknown"})).collect::<Vec<_>>()})
        }).collect();
        let exact = i
            .search(
                Query {
                    q: "ho chu dem ten nguoi yeu cau",
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        let hit = exact
            .hits
            .iter()
            .find(|h| h.doc_key == "chinhphu:219043")
            .unwrap();
        assert_eq!(hit.anchor, Some("annex-p02"));
        assert_eq!(
            hit.pdf_sha256,
            "f986ea3b4eba555a1adc548bfe408f00f82aef27327993fa91b4829fa210d76e"
        );
        let family = i
            .search(
                Query {
                    q: "khong bi mat nang luc hanh vi dan su nam nu",
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        let family_hit = family
            .hits
            .iter()
            .find(|h| h.doc_key == "chinhphu:175351")
            .unwrap();
        assert_eq!(family_hit.anchor, Some("d8"));
        assert_eq!(
            family_hit.pdf_sha256,
            "5c8b6404a81129b5f90b9ff2cfb96701a178a81aacb86c12e9126a3a3abc87c1"
        );
        let consolidation = i
            .search(
                Query {
                    q: "121/VBHN-VPQH",
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        let hit = consolidation
            .hits
            .iter()
            .find(|h| h.doc_key == "chinhphu:215244")
            .unwrap();
        assert_eq!(
            hit.pdf_sha256,
            "c73259c908b0b39e601b1986782b3629a8b96fb4a457ac0370f1aadb378689f8"
        );
        let hue = i
            .search(
                Query {
                    q: "35/2026/NQ-HĐND",
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        let hue_hit = hue
            .hits
            .iter()
            .find(|h| h.doc_key == "huegov:63048")
            .unwrap();
        assert_eq!(
            hue_hit.pdf_sha256,
            "79b9eaa42c951200aca89c5d97378b55179018f3e91cde1704186df11bb9ee68"
        );
        assert_eq!(expected[0]["hits"][0]["doc_key"], "chinhphu:215927");
        assert_eq!(expected[1]["hits"][0]["doc_key"], "chinhphu:211201");
        assert_eq!(expected[2]["hits"][0]["doc_key"], "chinhphu:210543");
        if let Some(path) = std::env::var_os("VIETLAW_MULTI_SEARCH_VECTORS") {
            std::fs::write(path,json!({"index":serde_json::from_str::<serde_json::Value>(&index).unwrap(),"cases":expected}).to_string()).unwrap();
        }
    }
}
