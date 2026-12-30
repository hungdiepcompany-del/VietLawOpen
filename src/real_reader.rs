//! First individually reviewed official text reader. No generic corpus admission,
//! auto-fetching, live legal-status assertion, or AI invocation.
use crate::{
    audience::Audience,
    corpus::{CorpusDocument, CorpusError, DocumentText, OfficialSourceProof},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs, io,
    path::Path,
};

const DATA: &str = include_str!("../data/approved/tt-02-2025-tt-vpcp.json");
pub const APPROVED_DATA_SHA256: &str =
    "358354c9fa1f5f30f56c0efb2cfa4ff72d7d03697c4e73150234b6ab83d3bbee";
const PDF_SHA: &str = "174a21aae77ab52a3b5aa6de5c7c95b45b81c956e104187c0775a381e60aa4b0";
const PDF_URL: &str = "https://datafiles.chinhphu.vn/cpp/files/vbpq/2025/9/02-vpcp.signed.pdf";
const PORTAL_URL: &str =
    "https://vanban.chinhphu.vn/?classid=1&docid=215203&orggroupid=2&pageid=27160";
const ATTRIBUTION: &str = "Nguồn: Cục Thông tin và Truyền thông Chính phủ (www.chinhphu.vn)";
const DOC_PATH: &str = "documents/tt-02-2025-tt-vpcp/index.html";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    schema_version: u32,
    document: DocumentText,
    source_proof: OfficialSourceProof,
    source_locations: BTreeMap<String, Location>,
    current_legal_status: String,
    coverage_note: String,
    normalization_caveats: Vec<String>,
    metadata_conflict: String,
    signature_note: String,
    audience_tags: Vec<Category>,
    source_review: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Location {
    pdf_pages: Vec<u32>,
    #[serde(default)]
    clause_anchors: Vec<Clause>,
    #[serde(default)]
    form: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Clause {
    label: String,
    scope_id: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Category {
    audience: String,
    anchor: String,
    exact_quote: String,
    rationale: String,
}

pub struct VerifiedReaderDocument {
    pub(crate) document: CorpusDocument,
    pub(crate) location: BTreeMap<String, String>,
    pub(crate) coverage_note: String,
    pub(crate) caveats: Vec<String>,
    pub(crate) metadata_conflict: String,
    pub(crate) signature_note: String,
    pub(crate) audience: Audience,
}
pub fn sha256(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(64);
    for b in Sha256::digest(bytes) {
        write!(&mut out, "{b:02x}").expect("String");
    }
    out
}

/// Exact digest admission is deliberately one source version, not a general
/// approval API. Any changed text or metadata must be reviewed separately.
pub fn load_reviewed() -> Result<VerifiedReaderDocument, CorpusError> {
    load_exact(DATA)
}
fn load_exact(input: &str) -> Result<VerifiedReaderDocument, CorpusError> {
    if sha256(input.as_bytes()) != APPROVED_DATA_SHA256 {
        return Err(CorpusError("reviewed source digest mismatch"));
    }
    let record: Record =
        serde_json::from_str(input).map_err(|_| CorpusError("reviewed source schema"))?;
    let p = &record.source_proof;
    if record.schema_version != 1
        || record.source_review != "plain-normalized-text-reviewed-2026-12-30"
        || record.current_legal_status != "unknown"
        || p.portal_url != PORTAL_URL
        || p.signed_pdf_url != PDF_URL
        || p.pdf_sha256 != PDF_SHA
        || p.attribution != ATTRIBUTION
        || record.document.doc_key != "chinhphu:215203"
        || record.document.number != "02/2025/TT-VPCP"
        || record.document.issuer != "Văn phòng Chính phủ"
        || record.document.title != "Hướng dẫn thực hiện quy định về Công báo điện tử"
        || record.document.issued_on.as_deref() != Some("2025-09-05")
        || record.document.stated_effective_on.as_deref() != Some("2025-09-05")
        || record.document.sections.len() != 41
        || record.source_locations.len() != 41
        || record.normalization_caveats.len() != 3
        || record.metadata_conflict.is_empty()
        || record.signature_note.is_empty()
    {
        return Err(CorpusError("reviewed source identity or coverage changed"));
    }
    let document = CorpusDocument::official_intake(record.document, p)?;
    let mut location = BTreeMap::new();
    let mut pages = BTreeSet::new();
    let mut clauses = BTreeSet::new();
    for section in &document.text().sections {
        let loc = record
            .source_locations
            .get(&section.anchor)
            .ok_or(CorpusError("missing source page"))?;
        if loc.pdf_pages.is_empty()
            || loc.pdf_pages.iter().any(|n| !(1..=13).contains(n))
            || loc.pdf_pages.windows(2).any(|p| p[0] >= p[1])
            || loc.form.as_deref().is_some_and(|s| s.is_empty())
        {
            return Err(CorpusError("invalid source page label"));
        }
        for c in &loc.clause_anchors {
            if c.label.is_empty()
                || !c.scope_id.starts_with(&format!("{}-", section.anchor))
                || !clauses.insert(&c.scope_id)
            {
                return Err(CorpusError("invalid clause anchor provenance"));
            }
        }
        pages.extend(loc.pdf_pages.iter().copied());
        let label = loc
            .pdf_pages
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        location.insert(section.anchor.clone(), format!("Trang PDF {label}"));
    }
    if pages != (1..=13).collect() {
        return Err(CorpusError("missing pages"));
    }
    let [tag] = record.audience_tags.as_slice() else {
        return Err(CorpusError("exact source category required"));
    };
    if tag.audience != "public-administration"
        || tag.anchor != "d1"
        || tag.rationale.is_empty()
        || !document
            .section(&tag.anchor)
            .is_some_and(|s| !tag.exact_quote.is_empty() && s.text.contains(&tag.exact_quote))
    {
        return Err(CorpusError("category evidence mismatch"));
    }
    Ok(VerifiedReaderDocument{document,location,coverage_note:record.coverage_note.replace("tại source_proof.signed_pdf_url khi cần.","bằng liên kết bên dưới khi cần."),
 caveats:vec![
  "Quốc hiệu chuẩn hóa dấu: CỘNG HÒA; bản quét có thể viết CỘNG HOÀ.".into(),
  "Tiêu đề/ngày phụ lục ở trang 8 có dấu đóng chồng, một số ký tự chưa thể xác nhận chắc chắn. Đối chiếu PDF gốc.".into(),
  "Dấu chấm điền mẫu chuẩn hóa thành dấu ba chấm; ô bảng biểu diễn bằng tab, bố cục tuyến tính. Không tái tạo con dấu, chữ ký hay đồ họa.".into()
 ], metadata_conflict:"Bản ký và trang Chính phủ ghi ngày 05/09/2025; trang Công báo từng hiển thị 31/03/2017 bất thường. Dùng ngày trong bản ký và Điều 9 khoản 1 cho ngày ban hành và ngày hiệu lực ghi trên văn bản; không kết luận còn hiệu lực hiện tại.".into(),
 signature_note:"Kiểm tra tính toàn vẹn nội dung chữ ký PDF: hợp lệ; người ký ghi Trần Văn Sơn. Chưa xác minh chuỗi tin cậy của chứng thư.".into(), audience:Audience::PublicAdministration})
}

pub fn pages() -> Result<BTreeMap<String, String>, CorpusError> {
    let doc = load_reviewed()?;
    let mut out = BTreeMap::new();
    out.insert(
        "index.html".into(),
        crate::reader_view::render_catalog(&doc, Audience::All),
    );
    for facet in Audience::ALL {
        out.insert(
            format!("catalog/{}/index.html", facet.slug()),
            crate::reader_view::render_catalog(&doc, facet),
        );
    }
    out.insert(DOC_PATH.into(), crate::reader_view::render_document(&doc));
    Ok(out)
}
#[derive(Debug, PartialEq, Eq)]
pub struct Artifact {
    pub relative_path: String,
    pub size: usize,
    pub sha256: String,
}

/// Build only into a new directory. Stale/extra output is not reused, even
/// if it appears valid; never removes existing user files or fixture dumps.
pub fn build_reader(out: &Path) -> io::Result<Vec<Artifact>> {
    let expected = pages().map_err(io::Error::other)?;
    fs::create_dir(out)?;
    let mut receipt = Vec::new();
    for (name, text) in expected {
        let p = out.join(&name);
        fs::create_dir_all(
            p.parent()
                .ok_or_else(|| io::Error::other("invalid page path"))?,
        )?;
        use std::io::Write as _;
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&p)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        receipt.push(Artifact {
            relative_path: name,
            size: text.len(),
            sha256: sha256(text.as_bytes()),
        });
    }
    let found = list_files(out, out)?;
    let want: BTreeSet<_> = receipt.iter().map(|r| r.relative_path.clone()).collect();
    if found != want {
        return Err(io::Error::other("unexpected output"));
    }
    Ok(receipt)
}
fn list_files(root: &Path, dir: &Path) -> io::Result<BTreeSet<String>> {
    let mut result = BTreeSet::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let t = entry.file_type()?;
        if t.is_dir() {
            result.extend(list_files(root, &path)?);
        } else if t.is_file() {
            let rel = path.strip_prefix(root).map_err(io::Error::other)?;
            let rel = rel
                .components()
                .map(|c| {
                    c.as_os_str()
                        .to_str()
                        .ok_or_else(|| io::Error::other("non-UTF8 path"))
                })
                .collect::<io::Result<Vec<_>>>()?
                .join("/");
            result.insert(rel);
        } else {
            return Err(io::Error::other("unexpected output type"));
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_gate_and_page_coverage() {
        let d = load_reviewed().unwrap();
        assert_eq!(d.document.text().sections.len(), 41);
        assert_eq!(d.location.len(), 41);
        assert_eq!(d.document.source_proof().unwrap().pdf_sha256, PDF_SHA);
        assert!(load_exact(&DATA.replace("2025-09-05", "2017-03-31")).is_err());
        assert!(load_exact(&format!("{DATA}\n")).is_err());
    }
    #[test]
    fn output_reader_has_all_anchors_and_caveats() {
        let d = load_reviewed().unwrap();
        let p = pages().unwrap();
        assert_eq!(p.len(), 9);
        let h = &p[DOC_PATH];
        for s in &d.document.text().sections {
            assert!(
                h.contains(&format!("id=\"{}\"", s.anchor)),
                "missing {}",
                s.anchor
            );
        }
        assert!(
            h.contains(PDF_URL)
                && h.contains(ATTRIBUTION)
                && h.contains("Chưa xác minh")
                && h.contains("Chưa có tóm tắt AI")
        );
        assert!(h.contains("41") && h.contains("13") && h.contains("trang 8"));
        assert!(!h.contains("<script") && !h.contains("<img"));
    }
    #[test]
    fn only_relevant_audience_has_document() {
        let p = pages().unwrap();
        for facet in Audience::ALL {
            let page = &p[&format!("catalog/{}/index.html", facet.slug())];
            let has = page.contains("/documents/tt-02-2025-tt-vpcp/");
            assert_eq!(
                has,
                matches!(facet, Audience::All | Audience::PublicAdministration),
                "{}",
                facet.slug()
            );
        }
    }
    #[test]
    fn immutable_output_is_deterministic_and_refuses_existing() {
        let base =
            std::env::temp_dir().join(format!("vietlaw-real-reader-test-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let a = base.join("one");
        let b = base.join("two");
        let x = build_reader(&a).unwrap();
        let y = build_reader(&b).unwrap();
        assert_eq!(x, y);
        assert_eq!(x.len(), 9);
        for f in &x {
            assert_eq!(
                sha256(&fs::read(a.join(&f.relative_path)).unwrap()),
                f.sha256
            );
        }
        fs::write(a.join("foreign.jsonl"), "do not modify").unwrap();
        assert!(build_reader(&a).is_err());
        assert_eq!(
            fs::read_to_string(a.join("foreign.jsonl")).unwrap(),
            "do not modify"
        );
        fs::remove_dir_all(base).unwrap();
    }
}
