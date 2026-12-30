//! Explicit, independently verified dated legal source event. This is not an
//! as-of-now validity resolver or a complete reading copy of the later decree.
use crate::{
    corpus::CorpusError,
    document_view::esc,
    real_reader::{VerifiedReaderDocument, sha256},
};
use serde::Deserialize;
use std::fmt::Write;

const DATA: &str = include_str!("../data/evidence/nd76-cessation-source-event.json");
const DATA_SHA: &str = "b729e9f99c7281bf2793994677623a4bd80ba6c61d13c41b0461536d446e481c";
const TARGET: &str = include_str!("../data/approved/nghi-dinh-76-2024-nd-cp.json");
const TARGET_KEY: &str = "chinhphu:210543";
const TARGET_NUMBER: &str = "76/2024/NĐ-CP";
const TARGET_PDF: &str = "df1bf46267d805db185e1163335f40392fdc1fc120f710e38dcf9140916c8cab";
const GOV_RECORD: &str = "https://vanban.chinhphu.vn/?classid=0&docid=219249&pageid=27160";
const GOV_PDF: &str =
    "https://datafiles.chinhphu.vn/cpp/files/vbpq/2026/8/335_2026_nd-cp_21082026-signed.signed.pdf";
const GOV_SHA: &str = "99d38442ffc567a3787e0aee2b46fdea4acff1ced29f247ab33c7bfd1cf79120";
const GAZ_RECORD: &str =
    "https://congbao.chinhphu.vn/van-ban/nghi-dinh-so-335-2026-nd-cp-470340.htm";
const GAZ_PDF: &str = "https://congbaocdn.chinhphu.vn/180507251028987904/2026/9/4/470340-1787910774_v1_1788515197_signed.pdf";
const GAZ_SHA: &str = "b54684992d9da703dd7bb4f9d6325ce95b6e924d289d037ce125b1412da2738a";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edition {
    kind: String,
    record_url: String,
    pdf_url: String,
    pdf_sha256: String,
    bytes: u64,
    page_count: u32,
    physical_pages: Vec<u32>,
    printed_pages: Vec<u32>,
    attribution: String,
    signature_note: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    schema_version: u32,
    event_kind: String,
    event_on: String,
    reviewed_on: String,
    target_key: String,
    target_number: String,
    target_record_sha256: String,
    target_pdf_sha256: String,
    target_scope: String,
    source_number: String,
    source_key: String,
    source_issuer: String,
    source_issued_on: String,
    current_status: String,
    source_gate: String,
    source_editions: Vec<Edition>,
    article_32_1: String,
    article_32_2: String,
    transitional_caveat: String,
    review_boundary: String,
}

fn verify(doc: &VerifiedReaderDocument, raw: &str) -> Result<Evidence, CorpusError> {
    if sha256(raw.as_bytes()) != DATA_SHA {
        return Err(CorpusError("source event receipt digest"));
    }
    let e: Evidence = serde_json::from_str(raw).map_err(|_| CorpusError("source event schema"))?;
    let target = doc.document.text();
    if e.schema_version != 1
        || e.event_kind != "express_whole_document_cessation"
        || e.event_on != "2026-10-05"
        || e.reviewed_on != "2026-12-30"
        || e.target_key != TARGET_KEY
        || e.target_number != TARGET_NUMBER
        || target.doc_key != TARGET_KEY
        || target.number != TARGET_NUMBER
        || target.issued_on.as_deref() != Some("2024-07-01")
        || e.target_record_sha256 != sha256(TARGET.as_bytes())
        || e.target_pdf_sha256 != TARGET_PDF
        || doc.document.source_proof().map(|p| p.pdf_sha256.as_str()) != Some(TARGET_PDF)
        || e.target_scope != "whole_document"
        || e.source_number != "335/2026/NĐ-CP"
        || e.source_key != "chinhphu:219249"
        || e.source_issuer != "Chính phủ"
        || e.source_issued_on != "2026-08-21"
        || e.current_status != "unknown_unchecked_later_history"
        || e.source_gate != "two_independent_official_editions_bare_normative_evidence_only"
        || e.source_editions.len() != 2
        || e.article_32_1 != "1. Nghị định này có hiệu lực thi hành từ ngày 05 tháng 10 năm 2026."
        || !e
            .article_32_2
            .contains("Nghị định số 76/2024/NĐ-CP ngày 01 tháng 7 năm 2024")
        || !e
            .article_32_2
            .ends_with("hết hiệu lực kể từ ngày Nghị định này có hiệu lực.")
        || !e
            .transitional_caveat
            .contains("01/07/2026, không phải ngày hết hiệu lực")
        || !e
            .review_boundary
            .contains("Chưa rà soát đầy đủ mọi sự kiện")
    {
        return Err(CorpusError("source event identity or scope"));
    }
    for (edition, expected) in e.source_editions.iter().zip([
        (
            "government",
            GOV_RECORD,
            GOV_PDF,
            GOV_SHA,
            18429118,
            49,
            [27, 28],
            "Cục Thông tin và Truyền thông Chính phủ (www.chinhphu.vn)",
        ),
        (
            "gazette",
            GAZ_RECORD,
            GAZ_PDF,
            GAZ_SHA,
            964019,
            48,
            [29, 30],
            "Công báo (congbao.chinhphu.vn), số 500 ngày 05/09/2026",
        ),
    ]) {
        if (
            edition.kind.as_str(),
            edition.record_url.as_str(),
            edition.pdf_url.as_str(),
            edition.pdf_sha256.as_str(),
            edition.bytes,
            edition.page_count,
            edition.printed_pages.as_slice(),
            edition.attribution.as_str(),
        ) != (
            expected.0,
            expected.1,
            expected.2,
            expected.3,
            expected.4,
            expected.5,
            expected.6.as_slice(),
            expected.7,
        ) || edition.physical_pages != [27, 28]
            || edition.signature_note.is_empty()
        {
            return Err(CorpusError("source event edition provenance"));
        }
    }
    Ok(e)
}

/// Scoped notice for the exact previously admitted NĐ76 only. On all other
/// documents emit nothing; an incorrect receipt fails the entire static build.
pub fn render_notice(doc: &VerifiedReaderDocument, compact: bool) -> Result<String, CorpusError> {
    if doc.document.text().doc_key != TARGET_KEY {
        return Ok(String::new());
    }
    let e = verify(doc, DATA)?;
    if compact {
        return Ok(format!(
            "<p class=\"small\"><strong>Nguồn ghi nhận hết hiệu lực toàn bộ từ 05/10/2026:</strong> khoản 1, 2 Điều 32 NĐ 335/2026/NĐ-CP. <a href=\"{}#source-status-event\">Xem chứng cứ và giới hạn</a>.</p>",
            esc(&doc.route)
        ));
    }
    let mut h = String::from(
        "<section class=\"notice\" aria-labelledby=\"source-status-event\"><h2 id=\"source-status-event\">Chứng cứ về mốc hết hiệu lực</h2><p><strong>Theo khoản 1, 2 Điều 32 Nghị định 335/2026/NĐ-CP, toàn bộ Nghị định 76/2024/NĐ-CP hết hiệu lực từ 05/10/2026.</strong> Đây là mốc ghi rõ trong văn bản ban hành sau, được đối chiếu ngày 30/12/2026.</p>",
    );
    write!(h, "<p>{}</p><p>{}</p><details><summary>Đọc chứng cứ nguồn (Điều 32 khoản 1, 2)</summary><p class=\"source-text\">{}</p><p class=\"source-text\">{}</p><ul>",
        esc(&e.review_boundary),esc(&e.transitional_caveat),esc(&e.article_32_1),esc(&e.article_32_2)).unwrap();
    for s in &e.source_editions {
        write!(h,"<li><strong>{}</strong> · <a href=\"{}\">Hồ sơ chính thức</a> · <a href=\"{}#page=27\">PDF: trang vật lý 27</a> · <a href=\"{}#page=28\">trang 28</a> (trang in {}–{}). <span class=\"small\">SHA-256: {}. {}</span></li>",
            esc(&s.attribution),esc(&s.record_url),esc(&s.pdf_url),esc(&s.pdf_url),s.printed_pages[0],s.printed_pages[1],esc(&s.pdf_sha256),esc(&s.signature_note)).unwrap();
    }
    h.push_str("</ul></details><p class=\"small\">Chỉ trích dẫn hai khoản làm chứng cứ; chưa đưa toàn văn NĐ335 vào kho. Nội dung dưới đây vẫn là bản gốc NĐ76 đã lưu để tra cứu lịch sử.</p></section>");
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_event_and_distinct_transition_dates() {
        let docs = crate::real_reader::load_registry().unwrap();
        let target = docs
            .iter()
            .find(|d| d.document.text().doc_key == TARGET_KEY)
            .unwrap();
        let event = verify(target, DATA).unwrap();
        assert_eq!(event.event_on, "2026-10-05");
        assert_eq!(event.source_editions[0].printed_pages, [27, 28]);
        assert_eq!(event.source_editions[1].printed_pages, [29, 30]);
        let reader = render_notice(target, false).unwrap();
        assert!(reader.contains("toàn bộ Nghị định 76/2024/NĐ-CP hết hiệu lực từ 05/10/2026"));
        assert!(reader.contains("01/07/2026, không phải ngày hết hiệu lực"));
        assert!(reader.contains("Chưa rà soát đầy đủ mọi sự kiện"));
        assert!(reader.contains(GOV_SHA) && reader.contains(GAZ_SHA));
        assert!(
            render_notice(target, true)
                .unwrap()
                .contains("#source-status-event")
        );
        for doc in docs
            .iter()
            .filter(|d| d.document.text().doc_key != TARGET_KEY)
        {
            assert!(render_notice(doc, false).unwrap().is_empty());
            assert!(render_notice(doc, true).unwrap().is_empty());
        }
        assert!(verify(target, &DATA.replace("2026-10-05", "2026-07-01")).is_err());
        assert!(verify(target, &DATA.replace("whole_document", "partial")).is_err());
    }
}
