//! Exact source-specific Huế pair: dated observed authority metadata and scoped
//! express amendment, not a current-rate calculator or whole-status resolver.
use crate::{
    corpus::CorpusError,
    document_view::esc,
    real_reader::{VerifiedReaderDocument, sha256},
};
use serde_json::Value;
use std::fmt::Write;

const REVIEW: &str = include_str!("../data/evidence/hue21-hue35-provenance-review.json");
pub const REVIEW_SHA: &str = "a4e899aa02d0bca24fde9f24440cd6c70d9d297e891d0fcc62d2c2595dbef312";
const KEY21: &str = "huegov:45261";
const KEY35: &str = "huegov:63048";
const RECORD21: &str = include_str!("../data/approved/hue-nq-21-2024-nq-hdnd.json");
const RECORD35: &str = include_str!("../data/approved/hue-nq-35-2026-nq-hdnd.json");
const PORTAL21: &str = "https://hue.gov.vn/Trang-chu/He-thong-van-ban-phap-luat/doc/all/vb/45261";
const PORTAL35: &str = "https://hue.gov.vn/Trang-chu/He-thong-van-ban-phap-luat/doc/all/vb/63048";
const PDF21: &str =
    "https://hue.gov.vn/Portals/0/VBPL/Nam2024/T11/000.00.00.K57-21-2024-NQ-HDND-2024-PL1.pdf";
const PDF35: &str = "https://hue.gov.vn/Portals/0/Uploads/VBPL/Nam2026/Thang8/000.00.00.K57-35-2026-NQ-HDND-2026-PL1.pdf";
const SHA21: &str = "6135d9556a8e19105fba4c4980903db04aafa1ca2c1fa39246d743a5a59f5ac7";
const SHA35: &str = "79b9eaa42c951200aca89c5d97378b55179018f3e91cde1704186df11bb9ee68";
const ROUTE21: &str = "/documents/hue-nq-21-2024-nq-hdnd/";
const ROUTE35: &str = "/documents/hue-nq-35-2026-nq-hdnd/";

fn receipt(raw: &str) -> Result<Value, CorpusError> {
    if sha256(raw.as_bytes()) != REVIEW_SHA {
        return Err(CorpusError("Huế pair review receipt digest"));
    }
    let r: Value = serde_json::from_str(raw).map_err(|_| CorpusError("Huế pair review schema"))?;
    let e = &r["directional_event"];
    if r["schema_version"] != 1
        || r["reviewed_on"] != "2026-12-30"
        || r["source_gate"] != "exact_two_individual_bare_normative_records_hue_only"
        || r["jurisdiction"] != "Thành phố Huế only (original tỉnh Thừa Thiên Huế)"
        || r["source_records"].as_array().map(Vec::len) != Some(2)
        || e["source_key"] != KEY35
        || e["target_key"] != KEY21
        || e["stated_event_on"] != "2026-09-01"
        || e["not_whole_repeal"] != true
        || e["current_status"] != "unknown"
        || r["source_records"][0]["observed_status_label"] != "Bị sửa đổi từ ngày 01/09/2026"
        || r["source_records"][1]["observed_nominal_field"] != "Có hiệu lực từ ngày 01/09/2026"
    {
        return Err(CorpusError("Huế pair scope and observed metadata"));
    }
    for (i, key, portal, pdf, hash, record, pages) in [
        (0, KEY21, PORTAL21, PDF21, SHA21, RECORD21, 3),
        (1, KEY35, PORTAL35, PDF35, SHA35, RECORD35, 2),
    ] {
        let s = &r["source_records"][i];
        if s["key"] != key
            || s["record_url"] != portal
            || s["pdf_url"] != pdf
            || s["pdf_sha256"] != hash
            || s["approved_record_sha256"] != sha256(record.as_bytes())
            || s["physical_pages"] != pages
            || s["sections"] != 8
        {
            return Err(CorpusError("Huế pair source proof"));
        }
    }
    Ok(r)
}
fn verify_doc(
    d: &VerifiedReaderDocument,
    key: &str,
    pdf_sha: &str,
    number: &str,
) -> Result<(), CorpusError> {
    if d.document.text().doc_key != key
        || d.document.text().number != number
        || d.document.source_proof().map(|p| p.pdf_sha256.as_str()) != Some(pdf_sha)
    {
        return Err(CorpusError("Huế pair document identity"));
    }
    Ok(())
}
pub fn verify_pair(
    a: &VerifiedReaderDocument,
    b: &VerifiedReaderDocument,
) -> Result<(), CorpusError> {
    verify_doc(a, KEY21, SHA21, "21/2024/NQ-HĐND")?;
    verify_doc(b, KEY35, SHA35, "35/2026/NQ-HĐND")?;
    let r = receipt(REVIEW)?;
    for (anchor, k) in [
        ("d1", "source_article_1_quote"),
        ("d2", "source_article_2_quote"),
        ("d3", "source_article_3_quote"),
    ] {
        let section = b
            .document
            .section(anchor)
            .ok_or(CorpusError("Huế amendment source anchor"))?;
        if r["directional_event"][k] != section.text
            || b.location.get(anchor).map(String::as_str) != Some("Trang PDF 1")
        {
            return Err(CorpusError("Huế amendment quote/page"));
        }
    }
    if !a.document.section("d1").is_some_and(|s|s.text.contains("Cơ quan thu lệ phí: Sở Xây dựng; Ban Quản lý Khu kinh tế, công nghiệp tỉnh; Ủy ban nhân dân cấp huyện.")) {
        return Err(CorpusError("Huế original scope"));
    }
    Ok(())
}
pub fn render_notice(d: &VerifiedReaderDocument, compact: bool) -> Result<String, CorpusError> {
    let original = match d.document.text().doc_key.as_str() {
        KEY21 => true,
        KEY35 => false,
        _ => return Ok(String::new()),
    };
    if original {
        verify_doc(d, KEY21, SHA21, "21/2024/NQ-HĐND")?;
    } else {
        verify_doc(d, KEY35, SHA35, "35/2026/NQ-HĐND")?;
    }
    let r = receipt(REVIEW)?;
    if compact {
        return Ok(if original {
            format!(
                "<p class=\"small\"><strong>Chỉ địa bàn Huế: </strong>Hồ sơ chính thức ghi bị sửa đổi từ 01/09/2026. <a href=\"{}#hue-source-amendment\">Xem phạm vi sửa đổi và nguồn</a>; không phải mức thu hiện hành.</p>",
                ROUTE21
            )
        } else {
            format!(
                "<p class=\"small\"><strong>Chỉ địa bàn Huế:</strong> sửa cơ quan thu và tên địa bàn từ mốc ghi trong nguồn 01/09/2026; <a href=\"{}#hue-source-amendment\">xem văn bản liên quan</a>. Không quy định mức tiền mới.</p>",
                ROUTE35
            )
        });
    }
    let mut h = String::from(
        "<section class=\"notice\" aria-labelledby=\"hue-source-amendment\"><h2 id=\"hue-source-amendment\">Phạm vi Huế và quan hệ sửa đổi</h2>",
    );
    if original {
        write!(h,"<p><strong>Hồ sơ chính thức ghi “Bị sửa đổi từ ngày 01/09/2026”</strong> (đối chiếu trực tiếp 30/12/2026, 09:30:06 UTC). Xem <a href=\"{}\">bản sửa đổi NQ35/2026/NQ-HĐND</a> và <a href=\"{}\">hồ sơ nguồn</a>. Bảng thu dưới đây là bản gốc năm 2024, không phải mức lệ phí đã xác minh hiện hành.</p>",ROUTE35,esc(PORTAL21)).unwrap();
    } else {
        write!(h,"<p>Chỉ địa bàn thành phố Huế. Nghị quyết này sửa một số nội dung của <a href=\"{}\">NQ21/2024/NQ-HĐND bản gốc</a>; <a href=\"{}\">hồ sơ sửa đổi</a> và Điều 3 ghi mốc 01/09/2026.</p>",ROUTE21,esc(PORTAL35)).unwrap();
    }
    h.push_str("<p>Điều 1 thay điểm a khoản 4 Điều 1 về cơ quan thu lệ phí; Điều 2 thay tên địa bàn tại đúng tên gọi nghị quyết, tiêu đề Điều 1, khoản 1 và điểm a khoản 2 Điều 1. Điều 3 quy định phần nội dung không trái vẫn tiếp tục triển khai. Không sửa toàn bộ hoặc xác nhận toàn bộ tình trạng hiệu lực hiện tại; không có mức thu mới trong văn bản sửa đổi.</p><details><summary>Đối chiếu khoản sửa đổi và mốc nguồn</summary>");
    let e = &r["directional_event"];
    for (k, n) in [
        ("source_article_1_quote", 1),
        ("source_article_2_quote", 2),
        ("source_article_3_quote", 3),
    ] {
        let q = e[k].as_str().ok_or(CorpusError("Huế exact quote"))?;
        write!(
            h,
            "<p><strong>Điều {} NQ35:</strong> <q>{}</q></p>",
            n,
            esc(q)
        )
        .unwrap();
    }
    write!(h,"<ul><li><a href=\"{}#page=2\">PDF gốc NQ21, trang 2</a></li><li><a href=\"{}#page=1\">PDF NQ35, trang 1 (Điều 1–3)</a></li><li>Nguồn: Cổng thông tin điện tử Thành phố Huế (hue.gov.vn)</li></ul></details><p class=\"small\">Chưa rà soát đầy đủ mọi thay đổi khác, không phải tư vấn lệ phí hay quy định ngoài Huế.</p></section>",esc(PDF21),esc(PDF35)).unwrap();
    Ok(h)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::CorpusDocument;
    #[test]
    fn exact_pair_scope_and_source_gate() {
        let docs = crate::real_reader::load_registry().unwrap();
        let a = docs
            .iter()
            .find(|d| d.document.text().doc_key == KEY21)
            .unwrap();
        let b = docs
            .iter()
            .find(|d| d.document.text().doc_key == KEY35)
            .unwrap();
        verify_pair(a, b).unwrap();
        assert!(
            render_notice(a, false)
                .unwrap()
                .contains("Bị sửa đổi từ ngày 01/09/2026")
        );
        assert!(
            render_notice(b, false)
                .unwrap()
                .contains("Không sửa toàn bộ")
        );
        assert!(render_notice(a, true).unwrap().contains(ROUTE21));
        assert!(render_notice(b, true).unwrap().contains(ROUTE35));
        assert!(receipt(&REVIEW.replace("2026-09-01", "2026-08-01")).is_err());
        let mut fake = a.document.text().clone();
        fake.doc_key = "huegov:99999".into();
        assert!(CorpusDocument::official_intake(fake, a.document.source_proof().unwrap()).is_err());
        let mut proof = b.document.source_proof().unwrap().clone();
        proof.signed_pdf_url = PDF21.into();
        assert!(CorpusDocument::official_intake(b.document.text().clone(), &proof).is_err());
        assert!(render_notice(&docs[0], false).unwrap().is_empty());
    }
}
