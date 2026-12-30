//! Reviewed directional statements from four exact reviewed source records.
//! Not validity::Event: dates are stated dates, not current legal status.
use crate::{
    corpus::{CorpusError, DocumentText, OfficialSourceProof},
    document_view::esc,
    real_reader::{VerifiedReaderDocument, sha256},
    vbpl::valid_date,
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

const DATA: &str = include_str!("../data/evidence/relations-additive.json");
const DATA_SHA: &str = "e406e2a5636a555a215321b4a6eacc3990ab9db1e661e5e37005e843278aa1b9";
const SOURCES: [&str; 5] = [
    include_str!("../data/approved/tt-25-2025-tt-bnv.json"),
    include_str!("../data/approved/nq-204-2025-qh15.json"),
    include_str!("../data/approved/tt-37-2026-tt-bnv.json"),
    include_str!("../data/approved/kh-03-2026-nq-hdnd.json"),
    include_str!("../data/approved/tt-47-2019-tt-btc.json"),
];

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
enum Relation {
    #[serde(rename = "express_amendment")]
    Amendment,
    #[serde(rename = "express_scoped_temporary_application")]
    TemporaryApplication,
    #[serde(rename = "express_reference_only")]
    Reference,
    #[serde(rename = "express_partial_repeal")]
    PartialRepeal,
    #[serde(rename = "express_ends_effect")]
    Cessation,
}
impl Relation {
    fn label(self) -> &'static str {
        match self {
            Self::Amendment => "Quy định sửa đổi, bổ sung",
            Self::TemporaryApplication => {
                "Quy định áp dụng có thời hạn trong phạm vi xác định (không phải sửa đổi toàn bộ văn bản)"
            }
            Self::Reference => "Chỉ viện dẫn quy định (không phải sửa đổi hoặc bãi bỏ)",
            Self::Cessation => "Nguồn ghi bãi bỏ văn bản được nêu (quan hệ lịch sử)",
            Self::PartialRepeal => {
                "Quy định bãi bỏ một phần (không khẳng định bãi bỏ toàn bộ văn bản)"
            }
        }
    }
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
enum QuoteField {
    Text,
    Label,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    source_doc_key: String,
    source_number: String,
    source_anchor: String,
    source_exact_quote_field: QuoteField,
    source_clause_registered: bool,
    exact_quote: String,
    source_pdf: String,
    source_portal: String,
    source_pdf_sha256: String,
    source_pdf_pages: Vec<u32>,
    target_number: String,
    target_document_key: Option<String>,
    target_verified_official_url: Option<String>,
    target_issuer: String,
    relation: Relation,
    target_scope: String,
    stated_event_on: String,
    stated_end_inclusive: Option<String>,
    jurisdiction: String,
    qualification: String,
    reviewed_on: String,
    current_target_status: String,
    checked_through: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pin {
    key: String,
    record_sha256: String,
    status: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Store {
    schema_version: u32,
    kind: String,
    sources: Vec<Pin>,
    relations: Vec<Evidence>,
    note: String,
}
#[derive(Deserialize)]
struct Record {
    document: DocumentText,
    source_proof: OfficialSourceProof,
    source_locations: BTreeMap<String, Location>,
    current_legal_status: String,
}
#[derive(Deserialize)]
struct Location {
    pdf_pages: Vec<u32>,
    #[serde(default)]
    clause_anchors: Vec<Clause>,
}
#[derive(Deserialize)]
struct Clause {
    label: String,
    scope_id: String,
}
/// Direct target links independently observed during candidate review (portal
/// aliases and original official PDFs are exact). A local route is used only
/// for the independently admitted TT130 target.
fn target_link(e: &Evidence) -> Result<Option<&str>, CorpusError> {
    let expected = match e.target_number.as_str() {
        "28/2021/TT-BLĐTBXH" => (
            Some("chinhphu:205413"),
            Some("https://vanban.chinhphu.vn/?docid=205413&pageid=27160"),
            "Bộ Lao động - Thương binh và Xã hội",
        ),
        "48/2024/QH15" => (
            Some("chinhphu:212476"),
            Some("https://vanban.chinhphu.vn/default.aspx?docid=212476&pageid=27160"),
            "Quốc hội",
        ),
        "10/2020/TT-BLĐTBXH" => (
            Some("vbpl:146696"),
            Some(
                "https://vbpl.vn/FileData/TW/Lists/vbpq/Attachments/146696/VanBanGoc_TT%2010%202020%20BL%C4%90TBXH.pdf#page=1",
            ),
            "Bộ Lao động - Thương binh và Xã hội",
        ),
        "52/2026/QH16" => (
            Some("chinhphu:220665"),
            Some("https://vanban.chinhphu.vn/?docid=220665&orggroupid=1&pageid=27160"),
            "Quốc hội",
        ),
        "45/2019/QH14" => (
            Some("chinhphu:198540"),
            Some(
                "https://vanban.chinhphu.vn/default.aspx?classid=1&docid=198540&orggroupid=1&pageid=27160",
            ),
            "Quốc hội",
        ),
        "13/2025/NQ-HĐND" => (
            None,
            Some(
                "https://congbaokhanhhoa.gov.vn/Portals/0/FileVanBans/13_2025_NQ_H%C4%90ND.signed.pdf#page=1",
            ),
            "HĐND tỉnh Khánh Hòa",
        ),
        "130/2017/TT-BTC" => (
            Some("chinhphu:193144"),
            Some("https://chinhphu.vn/default.aspx?docid=193144&pageid=27160"),
            "Bộ Tài chính",
        ),
        "05/2021/NQ-HĐND" => (None, None, "HĐND tỉnh Khánh Hòa"),
        "17/2020/NQ-HĐND" => (None, None, "HĐND tỉnh Ninh Thuận"),
        _ => return Err(CorpusError("unreviewed relation target")),
    };
    if (
        e.target_document_key.as_deref(),
        e.target_verified_official_url.as_deref(),
        e.target_issuer.as_str(),
    ) != expected
    {
        return Err(CorpusError("relation target identity not verified"));
    }
    Ok(e.target_verified_official_url.as_deref())
}

fn anchor(value: &str) -> Result<(&str, Option<u16>), CorpusError> {
    let (article, k) = value
        .split_once("-k")
        .map_or((value, None), |(a, k)| (a, Some(k)));
    let num = article
        .strip_prefix('d')
        .and_then(|s| s.parse::<u16>().ok())
        .filter(|n| *n > 0)
        .ok_or(CorpusError("invalid relation article"))?;
    if article != format!("d{num}") {
        return Err(CorpusError("noncanonical relation article"));
    }
    let clause = k
        .map(|s| {
            let k = s
                .parse::<u16>()
                .map_err(|_| CorpusError("invalid relation clause"))?;
            if k == 0 || k.to_string() != s {
                return Err(CorpusError("noncanonical relation clause"));
            }
            Ok(k)
        })
        .transpose()?;
    Ok((article, clause))
}
fn source_scope<'a>(e: &Evidence, record: &'a Record) -> Result<(&'a str, &'a str), CorpusError> {
    let (article, k) = anchor(&e.source_anchor)?;
    let section = record
        .document
        .sections
        .iter()
        .find(|s| s.anchor == article)
        .ok_or(CorpusError("missing relation section"))?;
    let loc = record
        .source_locations
        .get(article)
        .ok_or(CorpusError("missing relation source location"))?;
    if loc.pdf_pages != e.source_pdf_pages {
        return Err(CorpusError("relation page mismatch"));
    }
    let scoped = match (k, e.source_exact_quote_field) {
        (None, QuoteField::Text) => section.text.as_str(),
        (None, QuoteField::Label) => section.label.as_str(),
        (Some(k), QuoteField::Text) => {
            let expected = format!("{k}.");
            let registered = loc
                .clause_anchors
                .iter()
                .any(|c| c.scope_id == e.source_anchor && c.label == expected);
            if registered != e.source_clause_registered {
                return Err(CorpusError("relation clause registration mismatch"));
            }
            // KH03 article has no registered subanchor, but numbered paragraph
            // text is pinned and exact; we link only to the registered article.
            let start_prefix = format!("{k}. ");
            let next_prefix = k.checked_add(1).map(|n| format!("{n}. "));
            let start = section
                .text
                .match_indices(&start_prefix)
                .find(|(i, _)| *i == 0 || section.text.as_bytes()[i - 1] == b'\n')
                .map(|(i, _)| i)
                .ok_or(CorpusError("relation clause text missing"))?;
            let tail = &section.text[start..];
            let end = next_prefix.as_ref().and_then(|p| {
                tail.match_indices(p)
                    .find(|(i, _)| *i > 0 && tail.as_bytes()[i - 1] == b'\n')
                    .map(|(i, _)| i)
            });
            &tail[..end.unwrap_or(tail.len())]
        }
        (Some(_), QuoteField::Label) => return Err(CorpusError("clause cannot cite heading")),
    };
    if k.is_none() && !e.source_clause_registered {
        return Err(CorpusError("article registration missing"));
    }
    if e.exact_quote.trim().is_empty() || !scoped.contains(&e.exact_quote) {
        return Err(CorpusError("relation exact quote mismatch"));
    }
    Ok((&section.anchor, scoped))
}

fn validate(e: &Evidence, r: &Record) -> Result<(), CorpusError> {
    let proof = &r.source_proof;
    if r.current_legal_status != "unknown"
        || e.current_target_status != "unknown"
        || e.checked_through.is_some()
        || e.source_doc_key != r.document.doc_key
        || e.source_number != r.document.number
        || e.source_pdf != proof.signed_pdf_url
        || e.source_portal != proof.portal_url
        || e.source_pdf_sha256 != proof.pdf_sha256
        || e.reviewed_on != "2026-12-30"
        || !valid_date(&e.stated_event_on)
        || r.document.stated_effective_on.as_ref() != Some(&e.stated_event_on)
        || e.qualification.trim().is_empty()
        || e.target_scope.trim().is_empty()
    {
        return Err(CorpusError("relation source identity or date mismatch"));
    }
    let (_article, _scope) = source_scope(e, r)?;
    let _target = target_link(e)?;
    match e.source_doc_key.as_str() {
        "chinhphu:216423"
            if e.relation == Relation::Amendment
                && e.target_number == "28/2021/TT-BLĐTBXH"
                && e.source_exact_quote_field == QuoteField::Label => {}
        "chinhphu:214209"
            if e.relation == Relation::TemporaryApplication
                && e.target_number == "48/2024/QH15"
                && e.stated_end_inclusive.as_deref() == Some("2026-12-31") => {}
        "chinhphu:220948"
            if e.stated_event_on == "2027-03-01"
                && ((e.relation == Relation::Amendment
                    && e.target_number == "10/2020/TT-BLĐTBXH")
                    || (e.relation == Relation::Reference
                        && matches!(
                            e.target_number.as_str(),
                            "45/2019/QH14" | "52/2026/QH16"
                        ))) => {}
        "chinhphu:197642"
            if e.relation == Relation::Cessation
                && e.target_number == "130/2017/TT-BTC"
                && e.source_anchor == "d8-k2"
                && e.stated_event_on == "2019-09-20"
                && e.exact_quote.starts_with("2. Bãi bỏ ")
                && e.exact_quote
                    .contains("Thông tư số 130/2017/TT-BTC ngày 04 tháng 12 năm 2017") => {}
        "congbaokhanhhoa:23058"
            if e.jurisdiction == "tỉnh Khánh Hòa"
                && ((e.relation == Relation::PartialRepeal
                    && matches!(
                        e.target_number.as_str(),
                        "05/2021/NQ-HĐND" | "17/2020/NQ-HĐND"
                    ))
                    || (e.relation == Relation::Reference
                        && e.target_number == "13/2025/NQ-HĐND")) => {}
        _ => return Err(CorpusError("unsupported relation scope")),
    }
    if e.relation == Relation::TemporaryApplication
        && !r
            .document
            .sections
            .iter()
            .any(|s| s.anchor == "d2" && s.text.contains("đến hết ngày 31 tháng 12 năm 2026"))
    {
        return Err(CorpusError("temporary end not stated in source"));
    }
    if e.relation != Relation::TemporaryApplication && e.stated_end_inclusive.is_some() {
        return Err(CorpusError("unexpected relation end"));
    }
    if e.source_doc_key != "congbaokhanhhoa:23058"
        && e.jurisdiction != "national instrument; scope limited to stated provisions"
    {
        return Err(CorpusError("relation jurisdiction mismatch"));
    }
    Ok(())
}

fn load(data: &str, sources: &[&str]) -> Result<(Store, BTreeMap<String, Record>), CorpusError> {
    if sha256(data.as_bytes()) != DATA_SHA {
        return Err(CorpusError("additive relation evidence digest"));
    }
    let store: Store =
        serde_json::from_str(data).map_err(|_| CorpusError("additive relation schema"))?;
    if store.schema_version != 1
        || store.kind != "reviewed_directional_source_statements"
        || store.sources.len() != 5
        || store.relations.len() != 20
        || sources.len() != 5
        || store.note.trim().is_empty()
    {
        return Err(CorpusError("additive relation coverage"));
    }
    let mut records = BTreeMap::new();
    for raw in sources {
        let record: Record =
            serde_json::from_str(raw).map_err(|_| CorpusError("additive source schema"))?;
        let key = &record.document.doc_key;
        let mut pins = store.sources.iter().filter(|p| &p.key == key);
        let pin = pins.next().ok_or(CorpusError("additive source unpinned"))?;
        if pins.next().is_some()
            || pin.status != "unknown"
            || pin.record_sha256 != sha256(raw.as_bytes())
        {
            return Err(CorpusError("additive source record digest"));
        }
        if records.insert(key.clone(), record).is_some() {
            return Err(CorpusError("duplicate additive source"));
        }
    }
    let mut seen = BTreeSet::new();
    let mut counts = BTreeMap::new();
    for e in &store.relations {
        let r = records
            .get(&e.source_doc_key)
            .ok_or(CorpusError("unreviewed additive source"))?;
        validate(e, r)?;
        *counts.entry(e.source_doc_key.as_str()).or_insert(0) += 1;
        if !seen.insert((
            &e.source_doc_key,
            &e.source_anchor,
            &e.target_number,
            e.relation,
            &e.target_scope,
        )) {
            return Err(CorpusError("duplicate additive relation"));
        }
    }
    if counts
        != BTreeMap::from([
            ("chinhphu:216423", 1),
            ("chinhphu:214209", 1),
            ("chinhphu:220948", 14),
            ("congbaokhanhhoa:23058", 3),
            ("chinhphu:197642", 1),
        ])
    {
        return Err(CorpusError("additive relation source counts"));
    }
    Ok((store, records))
}

/// Render fragment for approved reader document. Returns empty for unrelated
/// documents. Caller must propagate Err and must not fold into validity state.
pub fn render_additive_relations(doc: &VerifiedReaderDocument) -> Result<String, CorpusError> {
    let (store, records) = load(DATA, &SOURCES)?;
    let Some(r) = records.get(&doc.document.text().doc_key) else {
        return Ok(String::new());
    };
    if &r.document != doc.document.text() || Some(&r.source_proof) != doc.document.source_proof() {
        return Err(CorpusError("reader differs from pinned additive source"));
    }
    let mut h = String::from(
        "<section class=\"panel\" aria-labelledby=\"additive-relations\"><h2 id=\"additive-relations\">Quan hệ văn bản được ghi trong nguồn</h2><p>Chiều quan hệ: văn bản đang đọc đến văn bản được dẫn chiếu. Mốc thời gian theo nội dung nguồn, không xác nhận hiệu lực hiện tại của bất kỳ văn bản nào.</p><ul>",
    );
    for e in store
        .relations
        .iter()
        .filter(|e| e.source_doc_key == r.document.doc_key)
    {
        let (article, _) = source_scope(e, r)?;
        let (_, clause) = anchor(&e.source_anchor)?;
        let label = format!(
            "Điều {}{}",
            article.strip_prefix('d').unwrap_or_default(),
            clause.map_or(String::new(), |k| format!(", khoản {k}"))
        );
        let jurisdiction = if e.jurisdiction == "tỉnh Khánh Hòa" {
            "Tỉnh Khánh Hòa"
        } else {
            "Văn bản trung ương; giới hạn trong quy định được nêu"
        };
        write!(h,"<li><strong>{}</strong>: <strong>{}</strong> ({}). Phạm vi: {}. Địa bàn/phạm vi nguồn: {}. Mốc ghi trong nguồn: {}.",
            e.relation.label(),esc(&e.target_number),esc(&e.target_issuer),esc(&e.target_scope),esc(jurisdiction),esc(&e.stated_event_on)).unwrap();
        if let Some(end) = &e.stated_end_inclusive {
            write!(h, " Đến hết ngày {} (bao gồm ngày này).", esc(end)).unwrap();
        }
        write!(
            h,
            " <a href=\"#{}\">{}</a> · <a href=\"{}\">PDF nguồn</a>. <q>{}</q>. {}",
            esc(article),
            esc(&label),
            esc(&e.source_pdf),
            esc(&e.exact_quote),
            esc(&e.qualification)
        )
        .unwrap();
        if let Some(url) = target_link(e)? {
            write!(
                h,
                " <a href=\"{}\">Nguồn chính thức của văn bản được dẫn chiếu</a>.",
                esc(url)
            )
            .unwrap();
            if e.target_document_key.as_deref() == Some("chinhphu:193144") {
                // Verify admitted registry target rather than inventing a reader route.
                let target = crate::real_reader::load_registry()?
                    .into_iter()
                    .find(|d| d.document.text().doc_key == "chinhphu:193144")
                    .ok_or(CorpusError("reviewed historical target missing"))?;
                if target.document.source_url() != url
                    || target.document.text().number != e.target_number
                {
                    return Err(CorpusError("reviewed historical target changed"));
                }
                write!(
                    h,
                    " <a href=\"{}\">Đọc văn bản lịch sử đã đối chiếu</a>.",
                    esc(&target.route)
                )
                .unwrap();
            } else {
                h.push_str(" (chưa có bản chữ tại đây).");
            }
        } else {
            h.push_str(" Chưa xác minh được liên kết nguồn riêng của văn bản được dẫn chiếu.");
        }
        h.push_str("</li>");
    }
    h.push_str("</ul></section>");
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::real_reader::load_registry;
    #[test]
    fn exact_records_projection_and_caveats() {
        let docs = load_registry().unwrap();
        let mut counts = BTreeMap::new();
        for d in &docs {
            let h = render_additive_relations(d).unwrap();
            if h.is_empty() {
                continue;
            }
            counts.insert(
                d.document.text().doc_key.as_str(),
                h.matches("<li>").count(),
            );
            assert!(h.contains("không xác nhận hiệu lực hiện tại"));
            if d.document.text().doc_key != "chinhphu:197642" {
                assert!(!h.contains("/documents/"));
            }
            match d.document.text().doc_key.as_str() {
                "chinhphu:214209" => {
                    assert!(h.contains("2026-12-31") && h.contains("không phải sửa đổi toàn bộ"))
                }
                "chinhphu:220948" => assert!(
                    h.contains("2027-03-01")
                        && h.contains("Chỉ viện dẫn quy định")
                        && h.contains("chuyển tiếp")
                ),
                "congbaokhanhhoa:23058" => assert!(
                    h.contains("Tỉnh Khánh Hòa")
                        && h.matches("Chưa xác minh được liên kết").count() == 2
                        && h.contains("không khẳng định bãi bỏ toàn bộ")
                ),
                "chinhphu:197642" => assert!(
                    h.contains("2019-09-20")
                        && h.contains("/documents/tt-130-2017-tt-btc/")
                        && h.contains("quan hệ lịch sử")
                ),
                _ => assert!(h.contains("Điểm e khoản 2 Điều 5")),
            }
        }
        assert_eq!(counts.values().sum::<usize>(), 20);
    }
    #[test]
    fn mutation_rejected_for_data_record_clauses_urls_and_scope() {
        assert!(load(&DATA.replace("2027-03-01", "2027-03-02"), &SOURCES).is_err());
        let changed = SOURCES[0].replace("pending", "review-marker");
        let changed = changed + " ";
        let mut raws = SOURCES;
        raws[0] = &changed;
        assert!(load(DATA, &raws).is_err());
        let (mut store, records) = load(DATA, &SOURCES).unwrap();
        let row = store
            .relations
            .iter_mut()
            .find(|e| e.source_doc_key == "chinhphu:220948" && e.source_anchor == "d1-k1")
            .unwrap();
        let rec = &records[&row.source_doc_key];
        row.source_anchor = "d1-k2".into();
        assert!(validate(row, rec).is_err());
        let row = store
            .relations
            .iter_mut()
            .find(|e| e.target_number == "05/2021/NQ-HĐND")
            .unwrap();
        row.target_verified_official_url = Some("https://evil.example/".into());
        assert!(validate(row, &records[&row.source_doc_key]).is_err());
        let row = store
            .relations
            .iter_mut()
            .find(|e| e.target_number == "13/2025/NQ-HĐND")
            .unwrap();
        row.jurisdiction = "Toàn quốc".into();
        assert!(validate(row, &records[&row.source_doc_key]).is_err());
    }
}
