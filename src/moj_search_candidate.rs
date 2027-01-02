//! Offline observation of MOJ citizen-guide search metadata only.
//! No API transport, source admission, legal-status evaluation or corpus write.

use crate::vbpl::StrictValue;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

const MAX_BYTES: usize = 1024 * 1024;
const MAX_ITEMS: usize = 256; // Local bound, NOT a provider quota.
const MAX_FIELD_BYTES: usize = 8192;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Hold {
    InvalidEnvelope,
    ProviderUnsuccessful,
    MissingPage,
    InvalidPage,
    InvalidItem,
    DuplicateId,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum LegalStatus {
    Unverified,
}

/// Raw provider metadata, not a normalized Candidate or admitted document.
/// Do not infer dates, canonical identity, authority or effectivity from this.
pub struct MetadataCandidate {
    pub id: String,
    pub doc_num: String,
    pub title: String,
    pub agency_name: String,
    pub doc_type: Option<DocTypeObservation>,
    pub issue_date: Option<String>,
    pub eff_from: Option<String>,
    pub eff_to: Option<String>,
    pub public_date: Option<String>,
    pub updated_date: Option<String>,
    pub source_document_id: Option<String>,
}

impl MetadataCandidate {
    pub const fn legal_status(&self) -> LegalStatus {
        LegalStatus::Unverified
    }
}

pub struct DocTypeObservation {
    pub id: Option<String>,
    pub name: Option<String>,
    pub code: Option<String>,
    pub parent_code: Option<String>,
    pub parent_name: Option<String>,
}

pub enum ItemObservation {
    CandidateOnly(MetadataCandidate),
    // Provider fields are optional; never synthesize local identity.
    HeldIncomplete,
}

pub struct SearchPageObservation {
    pub status_code: i64, // Provider integer, not assumed to be an HTTP status.
    pub page_number: Option<i64>,
    pub page_size: Option<i64>,
    pub data_total: Option<i64>,
    pub envelope_total: Option<i64>,
    pub items: Vec<ItemObservation>,
}

fn optional_string(o: &Map<String, Value>, key: &str) -> Result<Option<String>, Hold> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s))
            if s.len() <= MAX_FIELD_BYTES && !s.chars().any(char::is_control) =>
        {
            Ok(Some(s.clone()))
        }
        _ => Err(Hold::InvalidItem),
    }
}

fn optional_int(o: &Map<String, Value>, key: &str) -> Result<Option<i64>, Hold> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_i64().map(Some).ok_or(Hold::InvalidPage),
    }
}

fn doc_type(o: &Map<String, Value>) -> Result<Option<DocTypeObservation>, Hold> {
    match o.get("docType") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(v)) => Ok(Some(DocTypeObservation {
            id: optional_string(v, "id")?,
            name: optional_string(v, "name")?,
            code: optional_string(v, "code")?,
            parent_code: optional_string(v, "parentCode")?,
            parent_name: optional_string(v, "parentName")?,
        })),
        _ => Err(Hold::InvalidItem),
    }
}

fn nonblank(v: Option<String>) -> Option<String> {
    v.filter(|s| !s.trim().is_empty())
}

/// Decode only the documented metadata envelope. Unselected optional fields
/// (including content, URLs, related documents and effStatus) are not emitted.
/// The guide does not specify date wire formatting; keep observed strings raw
/// and hold unsupported types instead of inventing a date convention.
pub fn observe_search_metadata(bytes: &[u8]) -> Result<SearchPageObservation, Hold> {
    if bytes.len() > MAX_BYTES {
        return Err(Hold::InvalidEnvelope);
    }
    let StrictValue(payload) = serde_json::from_slice(bytes).map_err(|_| Hold::InvalidEnvelope)?;
    let o = payload.as_object().ok_or(Hold::InvalidEnvelope)?;
    let success = o
        .get("success")
        .and_then(Value::as_bool)
        .ok_or(Hold::InvalidEnvelope)?;
    let status_code = o
        .get("statusCode")
        .and_then(Value::as_i64)
        .ok_or(Hold::InvalidEnvelope)?;
    for key in ["message", "messageCode", "debugMessage"] {
        if o.get(key).and_then(Value::as_str).is_none() {
            return Err(Hold::InvalidEnvelope);
        }
    }
    if !success {
        return Err(Hold::ProviderUnsuccessful);
    }
    let data = o
        .get("data")
        .and_then(Value::as_object)
        .ok_or(Hold::MissingPage)?;
    let rows = data
        .get("items")
        .and_then(Value::as_array)
        .ok_or(Hold::MissingPage)?;
    if rows.len() > MAX_ITEMS {
        return Err(Hold::InvalidPage);
    }
    let mut seen = BTreeSet::new();
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let r = row.as_object().ok_or(Hold::InvalidItem)?;
        let id = nonblank(optional_string(r, "id")?);
        if let Some(ref i) = id {
            if !seen.insert(i.clone()) {
                return Err(Hold::DuplicateId);
            }
        }
        let number = nonblank(optional_string(r, "docNum")?);
        let title = nonblank(optional_string(r, "title")?);
        let issuer = nonblank(optional_string(r, "agencyName")?);
        let kind = doc_type(r)?;
        let issue_date = optional_string(r, "issueDate")?;
        let eff_from = optional_string(r, "effFrom")?;
        let eff_to = optional_string(r, "effTo")?;
        let public_date = optional_string(r, "publicDate")?;
        let updated_date = optional_string(r, "updatedDate")?;
        let source_document_id = optional_string(r, "sourceDocumentId")?;
        match (id, number, title, issuer) {
            (Some(id), Some(doc_num), Some(title), Some(agency_name)) => {
                items.push(ItemObservation::CandidateOnly(MetadataCandidate {
                    id,
                    doc_num,
                    title,
                    agency_name,
                    doc_type: kind,
                    issue_date,
                    eff_from,
                    eff_to,
                    public_date,
                    updated_date,
                    source_document_id,
                }));
            }
            _ => items.push(ItemObservation::HeldIncomplete),
        }
    }
    Ok(SearchPageObservation {
        status_code,
        page_number: optional_int(data, "pageNumber")?,
        page_size: optional_int(data, "pageSize")?,
        data_total: optional_int(data, "total")?,
        envelope_total: optional_int(o, "total")?,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moj_metadata_stays_candidate_only() {
        // Synthetic data, not a provider payload or legal citation.
        let fixture = r#"{"success":true,"statusCode":17,"message":"synthetic","messageCode":"","debugMessage":"discard","data":{"pageNumber":0,"pageSize":2,"total":2,"items":[{"id":"opaque-demo-1","docNum":"DEMO-ONLY","title":"Synthetic title","agencyName":"Synthetic agency","docType":{"id":"demo","name":"type-name","code":"type-code"},"issueDate":"raw-date-format","effStatus":{"code":"active","name":"unverified claim"},"document_url":"https://example.invalid/not-admitted","sourceDocumentId":"not-same-id"},{"id":"opaque-demo-2"}]}}"#;
        let observed = observe_search_metadata(fixture.as_bytes()).unwrap();
        assert_eq!(observed.status_code, 17);
        assert_eq!(observed.page_number, Some(0));
        assert_eq!(observed.data_total, Some(2));
        assert_eq!(observed.items.len(), 2);
        let ItemObservation::CandidateOnly(candidate) = &observed.items[0] else {
            panic!("expected metadata candidate");
        };
        assert_eq!(candidate.id, "opaque-demo-1");
        assert_eq!(candidate.issue_date.as_deref(), Some("raw-date-format"));
        assert_eq!(candidate.source_document_id.as_deref(), Some("not-same-id"));
        assert_eq!(
            candidate.doc_type.as_ref().unwrap().code.as_deref(),
            Some("type-code")
        );
        assert_eq!(candidate.legal_status(), LegalStatus::Unverified);
        assert!(matches!(
            &observed.items[1],
            ItemObservation::HeldIncomplete
        ));
        let duplicate = fixture.replace("opaque-demo-2", "opaque-demo-1");
        assert!(matches!(
            observe_search_metadata(duplicate.as_bytes()),
            Err(Hold::DuplicateId)
        ));
        let ambiguous =
            fixture.replace(r#""statusCode":17"#, r#""statusCode":17,"statusCode":200"#);
        assert!(matches!(
            observe_search_metadata(ambiguous.as_bytes()),
            Err(Hold::InvalidEnvelope)
        ));
        let absent = fixture.replace(r#""debugMessage":"discard","#, "");
        assert!(matches!(
            observe_search_metadata(absent.as_bytes()),
            Err(Hold::InvalidEnvelope)
        ));
        let unsuccess = fixture.replace(r#""success":true"#, r#""success":false"#);
        assert!(matches!(
            observe_search_metadata(unsuccess.as_bytes()),
            Err(Hold::ProviderUnsuccessful)
        ));
    }
}
