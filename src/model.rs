use serde_json::Value;

/// A pending synthetic observation, never a published legal document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub(crate) doc_key: String,
    pub(crate) observed_at: String,
    pub(crate) fingerprint: String,
    /// Original decoded JSON, including display strings and ordered provisions.
    pub(crate) payload: Value,
}

// Construction is restricted to the validated parser; consumers cannot forge a source or fingerprint.
impl Candidate {
    pub fn doc_key(&self) -> &str {
        &self.doc_key
    }
    pub fn observed_at(&self) -> &str {
        &self.observed_at
    }
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
    pub fn payload(&self) -> &Value {
        &self.payload
    }
}
