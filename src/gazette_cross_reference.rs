//! Reviewed-source cross-reference only. Never authenticates caller observations,
//! fetches a notice or PDF, resolves authoritatively by a slug, or admits text.
//! Initial contract is limited to centrally issued decrees with the observed
//! Gazette type/number + independent numeric record ID .htm shape.
use crate::{
    source_queue::{Disposition, Provider, QueueEntry, Receipt, compare},
    vbpl::valid_date,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewedFields {
    pub number: String,
    pub kind: String,
    pub issuer: String,
    pub subject: String,
    pub issued_on: String,
    pub stated_effective_on: String,
    pub observed_on: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GazetteReference {
    pub gazette_record_id: String,
    pub notice_url: String,
    pub metadata_url: String,
    pub fields: ReviewedFields,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistryReference {
    pub official_docid: String,
    pub record_url: String,
    pub title: String,
    pub observed_pdf_url: String,
    pub fields: ReviewedFields,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Hold {
    Scope,
    Identity,
    MetadataMismatch,
    MissingPdfLocator,
    Queue,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrossReferenceCandidate {
    // Distinct namespaces and original reviewed observations must travel
    // together; neither numeric ID is derived from the other.
    pub gazette: GazetteReference,
    pub registry: RegistryReference,
    // This is already the existing manual comparison contract, with NO
    // PDF bytes/hash/version and explicit MissingPdfEvidence.
    pub queue_entry: QueueEntry,
}
fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 9 && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit())
}
fn folded(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn sane(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.len() <= max && !s.chars().any(char::is_control)
}
fn decree_number(s: &str) -> Option<(&str, &str)> {
    let (serial, rest) = s.split_once('/')?;
    let (year, suffix) = rest.split_once('/')?;
    (valid_id(serial)
        && serial.len() <= 4
        && year.len() == 4
        && year.starts_with("20")
        && year.bytes().all(|b| b.is_ascii_digit())
        && suffix == "NĐ-CP")
        .then_some((serial, year))
}
fn strict_official_path(url: &str, prefix: &str) -> bool {
    url.strip_prefix(prefix).is_some_and(|s| {
        !s.is_empty()
            && s.len() <= 2048
            && !s.contains("..")
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.'))
    })
}
fn fields_valid(f: &ReviewedFields) -> bool {
    decree_number(&f.number).is_some()
        && folded(&f.kind) == "nghị định"
        && folded(&f.issuer) == "chính phủ"
        && sane(&f.subject, 2048)
        && valid_date(&f.issued_on)
        && valid_date(&f.stated_effective_on)
        && valid_date(&f.observed_on)
}
fn same_document(a: &ReviewedFields, b: &ReviewedFields) -> bool {
    a.number == b.number
        && folded(&a.kind) == folded(&b.kind)
        && folded(&a.issuer) == folded(&b.issuer)
        && folded(&a.subject) == folded(&b.subject)
        && a.issued_on == b.issued_on
        && a.stated_effective_on == b.stated_effective_on
        && a.observed_on == b.observed_on
}
/// Operator must supply exact independently observed official records and
/// explicitly reviewed nonpersonal document metadata. Equality is a HOLD/
/// review candidate signal, not a cryptographic identity, current legal status
/// or permission. Neither stated effective date nor PDF locator is inferred.
pub fn review_pair(
    g: GazetteReference,
    r: RegistryReference,
) -> Result<CrossReferenceCandidate, Hold> {
    if !fields_valid(&g.fields) || !fields_valid(&r.fields) || !sane(&r.title, 4096) {
        return Err(Hold::Scope);
    }
    if !valid_id(&g.gazette_record_id) || !valid_id(&r.official_docid) {
        return Err(Hold::Identity);
    }
    let (serial, year) = decree_number(&g.fields.number).ok_or(Hold::Scope)?;
    let notice = format!(
        "https://congbao.chinhphu.vn/van-ban/nghi-dinh-so-{serial}-{year}-nd-cp-{}.htm",
        g.gazette_record_id
    );
    let registry = format!(
        "https://vanban.chinhphu.vn/?classid=0&docid={}&pageid=27160",
        r.official_docid
    );
    let canonical = format!(
        "https://vanban.chinhphu.vn/?docid={}&pageid=27160",
        r.official_docid
    );
    // Metadata page can be the exact notice, or an independently inspected
    // official Gazette listing providing the issuer/subject fields.
    let provenance = g.metadata_url == notice
        || (strict_official_path(
            &g.metadata_url,
            "https://congbao.chinhphu.vn/van-ban-dang-cong-bao/",
        ) && g.metadata_url.ends_with(".htm"));
    if g.notice_url != notice
        || !provenance
        || !(r.record_url == registry || r.record_url == canonical)
    {
        return Err(Hold::Identity);
    }
    if !same_document(&g.fields, &r.fields)
        || !folded(&r.title).contains(&folded(&r.fields.number))
        || !folded(&r.title).contains(&folded(&r.fields.subject))
    {
        return Err(Hold::MetadataMismatch);
    }
    // Require the observed, official PDF locator and matching filename form,
    // not a document link guessed from the decree number.
    if !strict_official_path(
        &r.observed_pdf_url,
        "https://datafiles.chinhphu.vn/cpp/files/vbpq/",
    ) || r.observed_pdf_url.rsplit('/').next()
        != Some(format!("{serial}-ndcp.signed.pdf").as_str())
    {
        return Err(Hold::MissingPdfLocator);
    }
    let receipt = Receipt {
        schema_version: 1,
        provider: Provider::GovernmentPortal,
        source_id: r.official_docid.clone(),
        portal_url: canonical,
        observed_portal_url: r.record_url.clone(),
        title: r.title.clone(),
        number: r.fields.number.clone(),
        issuer: r.fields.issuer.clone(),
        jurisdiction: "Việt Nam".into(),
        issued_on: Some(r.fields.issued_on.clone()),
        stated_effective_on: Some(r.fields.stated_effective_on.clone()),
        observed_on: r.fields.observed_on.clone(),
        pdf_url: Some(r.observed_pdf_url.clone()),
        pdf_sha256: None,
    };
    let mut entries = compare(&[receipt], &[]).map_err(|_| Hold::Queue)?;
    let entry = entries.pop().ok_or(Hold::Queue)?;
    if !entries.is_empty() || entry.disposition != Disposition::MissingPdfEvidence {
        return Err(Hold::Queue);
    }
    Ok(CrossReferenceCandidate {
        gazette: g,
        registry: r,
        queue_entry: entry,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_gazette_and_registry_ids_stay_missing_pdf_evidence() {
        let fields = ReviewedFields {
            number: "12/2026/NĐ-CP".into(),
            kind: "Nghị định".into(),
            issuer: "CHÍNH PHỦ".into(),
            subject: "Về quy định thuế".into(),
            issued_on: "2026-04-01".into(),
            stated_effective_on: "2026-05-01".into(),
            observed_on: "2027-01-02".into(),
        };
        let g = GazetteReference {
            gazette_record_id: "987654".into(),
            notice_url: "https://congbao.chinhphu.vn/van-ban/nghi-dinh-so-12-2026-nd-cp-987654.htm"
                .into(),
            metadata_url:
                "https://congbao.chinhphu.vn/van-ban-dang-cong-bao/nghi-dinh-l1/trang-10.htm".into(),
            fields: fields.clone(),
        };
        let r = RegistryReference {
            official_docid: "123456".into(),
            record_url: "https://vanban.chinhphu.vn/?classid=0&docid=123456&pageid=27160".into(),
            title: "Nghị định số 12/2026/NĐ-CP của Chính phủ: Về quy định thuế".into(),
            observed_pdf_url:
                "https://datafiles.chinhphu.vn/cpp/files/vbpq/2026/4/12-ndcp.signed.pdf".into(),
            fields: ReviewedFields {
                issuer: "Chính phủ".into(),
                ..fields
            },
        };
        let out = review_pair(g.clone(), r.clone()).unwrap();
        assert_eq!(out.gazette.gazette_record_id, "987654");
        assert_eq!(out.queue_entry.source_key, "chinhphu:123456");
        assert_eq!(out.queue_entry.disposition, Disposition::MissingPdfEvidence);
        assert!(out.queue_entry.receipt.pdf_sha256.is_none());
        let mut different = r.clone();
        different.fields.stated_effective_on = "2026-05-02".into();
        assert_eq!(
            review_pair(g.clone(), different),
            Err(Hold::MetadataMismatch)
        );
        let mut wrong = g.clone();
        wrong.gazette_record_id = r.official_docid.clone();
        assert_eq!(review_pair(wrong, r.clone()), Err(Hold::Identity));
        let mut missing = r;
        missing.observed_pdf_url = String::new();
        assert_eq!(review_pair(g, missing), Err(Hold::MissingPdfLocator));
    }
}
