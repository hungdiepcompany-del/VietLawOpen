//! Bounded directional statements from the exact reviewed NĐ301 source.
//! Target records identify documents; their full text/status is not admitted here.
use crate::{
    corpus::CorpusError,
    document_view::esc,
    real_reader::{VerifiedReaderDocument, sha256},
};
use serde::Deserialize;
use std::{collections::BTreeMap, fmt::Write};

const DATA: &str = include_str!("../data/evidence/nd301-directional-relations.json");
const DATA_SHA: &str = "202d8136a187bdfa4463b78c40e043da701238b0cf2f7e8e74e4d5835005b42f";
const SOURCE: &str = include_str!("../data/approved/nd-301-2026-nd-cp.json");
const MAIN_SHA: &str = "ad5cf70c3cd44eab9da8e15405f68c7f9e8444b3071b27d640762f0a17006734";
const KEY: &str = "chinhphu:219043";
const TARGETS: [(&str, &str, &str, &str); 2] = [
    (
        "nd63",
        "63/2024/NĐ-CP",
        "chinhphu:210359",
        "https://vanban.chinhphu.vn/?classid=1&docid=210359&pageid=27160&typegroupid=4",
    ),
    (
        "civil_status",
        "03/2026/QH16",
        "chinhphu:218094",
        "https://vanban.chinhphu.vn/?docid=218094&pageid=27160&typegroupid=3",
    ),
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    number: String,
    record_key: String,
    portal: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Statement {
    anchor: String,
    kind: String,
    target: String,
    field: String,
    exact_quote: String,
    stated_date: String,
    pages: Vec<u32>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    schema_version: u32,
    source_doc_key: String,
    record_sha256: String,
    source_pdf_sha256: String,
    targets: BTreeMap<String, Target>,
    current_status: String,
    reviewed_on: String,
    rows: Vec<Statement>,
}

fn verified(doc: &VerifiedReaderDocument, raw: &str) -> Result<Evidence, CorpusError> {
    if sha256(raw.as_bytes()) != DATA_SHA {
        return Err(CorpusError("bundle relation evidence digest"));
    }
    let e: Evidence =
        serde_json::from_str(raw).map_err(|_| CorpusError("bundle relation schema"))?;
    if e.schema_version != 1
        || e.source_doc_key != KEY
        || doc.document.text().doc_key != KEY
        || e.record_sha256 != sha256(SOURCE.as_bytes())
        || e.source_pdf_sha256 != MAIN_SHA
        || e.current_status != "unknown"
        || e.reviewed_on != "2026-12-30"
        || e.rows.len() != 20
        || e.targets.len() != TARGETS.len()
    {
        return Err(CorpusError("bundle relation coverage"));
    }
    for (key, number, record_key, url) in TARGETS {
        let t = e
            .targets
            .get(key)
            .ok_or(CorpusError("unverified target record"))?;
        if (t.number.as_str(), t.record_key.as_str(), t.portal.as_str())
            != (number, record_key, url)
        {
            return Err(CorpusError("unverified target identity"));
        }
    }
    for (i, r) in e.rows.iter().enumerate() {
        let initial = format!("d{}", i + 1);
        let (anchor, kind, target, date, field) = match i {
            0..=14 => (
                initial.as_str(),
                "scoped_amendment",
                "nd63",
                "2026-09-01",
                "label",
            ),
            15 => ("d16", "partial_repeal", "nd63", "2026-09-01", "text"),
            16 => ("d17", "forms_replacement", "nd63", "2026-09-01", "label"),
            17 => ("d18", "prior_file_transition", "nd63", "2026-09-01", "text"),
            18 => (
                "d18",
                "prospective_reference",
                "civil_status",
                "2027-03-01",
                "text",
            ),
            19 => ("d18", "prospective_amendment", "nd63", "2027-03-01", "text"),
            _ => unreachable!(),
        };
        if (
            r.anchor.as_str(),
            r.kind.as_str(),
            r.target.as_str(),
            r.stated_date.as_str(),
            r.field.as_str(),
        ) != (anchor, kind, target, date, field)
        {
            return Err(CorpusError("bundle relation classification"));
        }
        let s = doc
            .document
            .text()
            .sections
            .iter()
            .find(|s| s.anchor == r.anchor)
            .ok_or(CorpusError("bundle relation anchor"))?;
        let (_, digest, pages) = doc
            .component_pages(anchor)
            .ok_or(CorpusError("bundle relation missing component"))?;
        if digest != MAIN_SHA
            || pages != r.pages
            || r.exact_quote.is_empty()
            || (field == "label" && s.label != r.exact_quote)
            || (field == "text" && !s.text.contains(&r.exact_quote))
        {
            return Err(CorpusError("bundle relation quote or component"));
        }
    }
    Ok(e)
}

pub fn render_bundle_relations(doc: &VerifiedReaderDocument) -> Result<String, CorpusError> {
    if doc.document.text().doc_key != KEY {
        return Ok(String::new());
    }
    let data = verified(doc, DATA)?;
    let mut h = String::from(
        "<section class=\"panel\" aria-labelledby=\"bundle-relations\"><h2 id=\"bundle-relations\">Văn bản được sửa đổi và điều khoản chuyển tiếp</h2><p>Nghị định này sửa đổi các phạm vi cụ thể của Nghị định 63/2024/NĐ-CP; không khẳng định bãi bỏ hoặc thay thế toàn bộ. Các mốc dưới đây ghi trong nguồn, không phải kết luận hiệu lực hiện tại.</p><details><summary>Phạm vi sửa đổi, bãi bỏ từng phần, thay mẫu và chuyển tiếp (20 mục chứng cứ)</summary><ol>",
    );
    for r in &data.rows {
        let label = match r.kind.as_str() {
            "scoped_amendment" => "Sửa đổi, bổ sung theo phạm vi nguồn",
            "partial_repeal" => "Bãi bỏ từng phần",
            "forms_replacement" => "Thay thế hai mẫu",
            "prior_file_transition" => "Chuyển tiếp hồ sơ đã tiếp nhận (có ngoại lệ)",
            "prospective_reference" => {
                "Viện dẫn có điều kiện trong tương lai (không sửa Luật Hộ tịch)"
            }
            "prospective_amendment" => "Thay cụm từ theo mốc tương lai",
            _ => return Err(CorpusError("bundle relation type")),
        };
        let t = &data.targets[&r.target];
        let (url, _, pages) = doc
            .component_pages(&r.anchor)
            .ok_or(CorpusError("bundle relation component"))?;
        write!(h,"<li><strong>{}</strong> · <a href=\"{}\">{}</a>. Mốc ghi trong nguồn: {}. <a href=\"#{}\">Đọc điều khoản</a> · <a href=\"{}#page={}\">PDF văn bản chính</a>. <q>{}</q></li>",
            esc(label),esc(&t.portal),esc(&t.number),esc(&r.stated_date),esc(&r.anchor),esc(url),pages[0],esc(&r.exact_quote)).unwrap();
    }
    h.push_str("</ol></details><p class=\"small\">Liên kết đích là hồ sơ nguồn chính thức, chưa nhập toàn văn hoặc kiểm chứng hiệu lực của văn bản đích. Mốc tích hợp phần mềm 01/01/2027 xem riêng tại Điều 18 khoản 3.</p></section>");
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_source_and_scoped_dates() {
        let docs = crate::real_reader::load_registry().unwrap();
        let doc = docs
            .iter()
            .find(|d| d.document.text().doc_key == KEY)
            .unwrap();
        let e = verified(doc, DATA).unwrap();
        assert_eq!(e.rows[15].kind, "partial_repeal");
        assert_eq!(e.rows[18].stated_date, "2027-03-01");
        assert_eq!(e.rows[18].target, "civil_status");
        let h = render_bundle_relations(doc).unwrap();
        assert!(h.contains("không sửa Luật Hộ tịch"));
        assert!(h.contains("01/01/2027"));
        assert!(h.contains("không khẳng định bãi bỏ hoặc thay thế toàn bộ"));
        assert!(h.contains("63/2024/NĐ-CP"));
        assert!(render_bundle_relations(&docs[0]).unwrap().is_empty());
        assert!(verified(doc, &DATA.replace("2027-03-01", "2026-09-01")).is_err());
    }
}
