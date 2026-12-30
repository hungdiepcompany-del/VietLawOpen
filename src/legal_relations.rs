//! Reviewed historical source statements only. These are NOT validity::Event inputs:
//! the resolver requires separately verified present-status coverage.
use crate::{
    corpus::CorpusError,
    document_view::esc,
    real_reader::{VerifiedReaderDocument, sha256},
};
use serde::Deserialize;
use std::{collections::BTreeSet, fmt::Write};
const DATA: &str = include_str!("../data/evidence/relations-reviewed.json");
// Candidate hash pins the exact reviewed evidence; change requires another review.
const DATA_SHA: &str = "fb1bbd297e5f4889c3453dc04b1a159559e2ce9cb965df25de6d885e01e4da1f";

#[derive(Debug, Deserialize, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
#[serde(rename_all = "snake_case")]
enum Relation {
    #[serde(rename = "express_ends_effect")]
    Cessation,
    #[serde(rename = "express_amendment")]
    Amendment,
    #[serde(rename = "express_repeal_via_amended_provision")]
    RepealViaAmendedProvision,
    #[serde(rename = "express_application_of_amended_standard")]
    ApplicationOfAmendedStandard,
}
impl Relation {
    fn label(self) -> &'static str {
        match self {
            Self::Cessation => "Quy định chấm dứt hiệu lực",
            Self::Amendment => "Quy định sửa đổi, bổ sung",
            Self::RepealViaAmendedProvision => "Quy định bãi bỏ qua điều khoản được sửa đổi",
            Self::ApplicationOfAmendedStandard => {
                "Quy định áp dụng mức chuẩn đã sửa đổi (không phải sửa đổi toàn bộ văn bản)"
            }
        }
    }
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    source_doc_key: String,
    source_number: String,
    source_anchor: String,
    source_portal: String,
    source_pdf: String,
    source_pdf_sha256: String,
    target_number: String,
    target_doc_key: Option<String>,
    target_portal: Option<String>,
    relation: Relation,
    stated_event_on: String,
    target_scope: String,
    scope_label: String,
    exact_quote: String,
    claim: String,
    corroboration: Option<String>,
    reviewed_on: String,
    current_target_status: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Store {
    schema_version: u32,
    relations: Vec<Evidence>,
}
fn source_anchor(a: &str) -> Option<(&str, String)> {
    let (section, clause) = a.split_once("-k").map_or((a, None), |(s, k)| (s, Some(k)));
    let n = section.strip_prefix('d')?.parse::<u16>().ok()?;
    if n == 0 || section != format!("d{n}") {
        return None;
    }
    let label = if let Some(k) = clause {
        let knum = k.parse::<u16>().ok()?;
        if knum == 0 || k != knum.to_string() {
            return None;
        }
        format!("Điều {n}, khoản {knum}")
    } else {
        format!("Điều {n}")
    };
    Some((section, label))
}
fn target_link(e: &Evidence) -> Result<Option<&str>, CorpusError> {
    match (&e.target_doc_key, &e.target_portal) {
        (None, None) => Ok(None),
        (Some(key), Some(url)) => {
            let id = key
                .strip_prefix("chinhphu:")
                .ok_or(CorpusError("relation target identity"))?;
            if id.is_empty()
                || !id.bytes().all(|b| b.is_ascii_digit())
                || *url != format!("https://vanban.chinhphu.vn/?docid={id}&pageid=27160")
            {
                return Err(CorpusError("relation target URL mismatch"));
            }
            Ok(Some(url))
        }
        _ => Err(CorpusError("relation target evidence incomplete")),
    }
}
/// The caller may render this fragment in the reader, but never send these
/// records into the current-status resolver. No local target route is generated.
pub fn render_reviewed_relations(doc: &VerifiedReaderDocument) -> Result<String, CorpusError> {
    render_exact(doc, DATA)
}
fn render_exact(doc: &VerifiedReaderDocument, data: &str) -> Result<String, CorpusError> {
    if sha256(data.as_bytes()) != DATA_SHA {
        return Err(CorpusError("relation evidence digest"));
    }
    let store: Store =
        serde_json::from_str(data).map_err(|_| CorpusError("relation evidence schema"))?;
    if store.schema_version != 1 || store.relations.len() != 13 {
        return Err(CorpusError("relation coverage"));
    }
    let mut out = String::new();
    let mut seen = BTreeSet::new();
    let mut count = 0;
    for e in store
        .relations
        .iter()
        .filter(|e| e.source_doc_key == doc.document.text().doc_key)
    {
        let p = doc
            .document
            .source_proof()
            .ok_or(CorpusError("relation source proof"))?;
        let (section, label) =
            source_anchor(&e.source_anchor).ok_or(CorpusError("relation source anchor"))?;
        let text = &doc
            .document
            .section(section)
            .ok_or(CorpusError("relation missing section"))?
            .text;
        if e.source_number != doc.document.text().number
            || e.source_portal != p.portal_url
            || e.source_pdf != p.signed_pdf_url
            || e.source_pdf_sha256 != p.pdf_sha256
            || e.current_target_status != "unknown"
            || e.reviewed_on != "2026-12-30"
            || e.scope_label.trim().is_empty()
            || e.claim.trim().is_empty()
            || e.exact_quote.trim().is_empty()
            || !text.contains(&e.exact_quote)
            || e.source_anchor.contains("-k")
                && !text.lines().any(|l| {
                    l.starts_with(&format!(
                        "{}. ",
                        e.source_anchor.split_once("-k").unwrap().1
                    ))
                })
            || e.target_number.trim().is_empty()
            || !crate::vbpl::valid_date(&e.stated_event_on)
            || !seen.insert((
                &e.source_anchor,
                &e.target_number,
                e.relation,
                &e.target_scope,
            ))
        {
            return Err(CorpusError("relation source mismatch"));
        }
        let target = target_link(e)?;
        if e.corroboration
            .as_ref()
            .is_some_and(|u| !u.starts_with("https://xaydungchinhsach.chinhphu.vn/"))
        {
            return Err(CorpusError("relation corroboration host"));
        }
        count += 1;
        write!(out, "<li><strong>{}</strong>: <strong>{}</strong>. Phạm vi: {}. Mốc ghi trong nguồn: {}. <a href=\"#{}\">{}</a> · <a href=\"{}\">PDF nguồn</a>. <q>{}</q>.",
            e.relation.label(), esc(&e.target_number), esc(&e.scope_label), esc(&e.stated_event_on), esc(section), esc(&label), esc(&e.source_pdf), esc(&e.exact_quote)).unwrap();
        if let Some(url) = target {
            write!(out, " <a href=\"{}\">Hồ sơ văn bản được dẫn chiếu</a> (không có bản chữ đã nhập ở đây).", esc(url)).unwrap();
        } else {
            out.push_str(" Chưa xác minh liên kết hồ sơ riêng của văn bản được dẫn chiếu.");
        }
        if e.target_number == "31/2024/QH15" && e.source_anchor == "d1-k2" {
            out.push_str(" Điều khoản này nêu ngoại lệ tại khoản 2 và khoản 3 Điều 252.");
        }
        if e.relation == Relation::RepealViaAmendedProvision {
            out.push_str(" Điều 1 khoản 4 của luật sửa đổi còn nêu quy định xử lý theo phương án đã được phê duyệt trong phạm vi điều khoản đó.");
        }
        out.push_str("</li>");
    }
    if count == 0 {
        return Ok(String::new());
    }
    Ok(format!(
        "<section class=\"panel\" aria-labelledby=\"relations\"><h2 id=\"relations\">Quan hệ văn bản được ghi trong nguồn</h2><p>Quan hệ từ văn bản đang đọc đến văn bản được dẫn chiếu; không xác nhận hiệu lực hiện tại của bất kỳ văn bản nào. Ngày dưới đây là mốc nêu trong điều khoản, không phải ngày kiểm tra hiệu lực.</p><ul>{out}</ul></section>"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::real_reader::load_registry;
    #[test]
    fn reviewed_projection_no_invented_routes_or_status() {
        let docs = load_registry().unwrap();
        let mut total = 0;
        for d in &docs {
            let h = render_reviewed_relations(d).unwrap();
            if h.is_empty() {
                continue;
            }
            total += h.matches("<li>").count();
            assert!(h.contains("không xác nhận hiệu lực hiện tại"));
            assert!(!h.contains("/documents/"));
            assert!(h.contains("PDF nguồn"));
        }
        assert_eq!(total, 13);
        let nq = docs
            .iter()
            .find(|d| d.document.text().doc_key == "chinhphu:215927")
            .unwrap();
        let h = render_reviewed_relations(nq).unwrap();
        assert!(h.contains("954/2020/UBTVQH14") && h.contains("Chưa xác minh liên kết"));
        let l = docs
            .iter()
            .find(|d| d.document.text().doc_key == "chinhphu:211201")
            .unwrap();
        let h = render_reviewed_relations(l).unwrap();
        assert!(
            h.contains("2025-01-01") && h.contains("2024-08-01") && h.contains("Khổ đầu khoản 4")
        );
    }
    #[test]
    fn any_evidence_mutation_rejected() {
        let d = load_registry().unwrap().remove(0);
        assert!(render_exact(&d, &DATA.replace("2025-09-05", "2025-09-06")).is_err());
    }
}
