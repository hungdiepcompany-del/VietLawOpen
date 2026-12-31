//! Private future acquired-source evidence handoff. Metadata discovery is not
//! content permission. No downloader, parser, legal status, CorpusDocument
//! construction, publication, or automatic rights grant. Actual trust is empty.
use crate::corpus::hex_hash;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const MAX_EVIDENCE: usize = 512 * 1024;
const MAX_METADATA: usize = 8192;
const MAX_BODY: u64 = 10 * 1024 * 1024;
const MAX_SCOPE_SECONDS: u64 = 30 * 86400;
const MAX_LEDGER: usize = 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Provider {
    Government,
    KhanhHoa,
    Hue,
    GazetteRss,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Component {
    Main,
    Annex,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    schema: u32,
    provider: Provider,
    portal_prefix: String,
    content_prefix: String,
    rights_review_sha256: String,
    eligibility_sha256: String,
    attribution_terms_sha256: String,
    approved_at_utc: u64,
    expires_at_utc: u64,
    max_total_body_bytes: u64,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CommittedMetadata {
    status: String,
    request_id: String,
    generation: u64,
    source: Provider,
    receipt_sha256: String,
    metadata_sha256: String,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ExpectedComponent {
    component: Component,
    exact_url: String,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    schema: u32,
    source_key: String,
    number: String,
    issuer: String,
    portal_url: String,
    current_legal_status: String,
    components: Vec<ExpectedComponent>,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ComponentEvidence {
    component: Component,
    exact_url: String,
    body_sha256: String,
    body_bytes: u64,
    page_count: u32,
    reviewed_blank_pages: Vec<u32>,
    complete: bool,
    extraction_sha256: String,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SectionEvidence {
    anchor: String,
    normalized_sha256: String,
    component: Component,
    physical_pages: Vec<u32>,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    schema: u32,
    scope_sha256: String,
    request_id: String,
    generation: u64,
    metadata_sha256: String,
    receipt_sha256: String,
    source_key: String,
    number: String,
    issuer: String,
    portal_url: String,
    current_legal_status: String,
    parser_version_sha256: String,
    verification_sha256: String,
    components: Vec<ComponentEvidence>,
    sections: Vec<SectionEvidence>,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Prior {
    source_key: String,
    identity_sha256: String,
    generation: u64,
    version_sha256: String,
    bodies_sha256: String,
    evidence_sha256: String,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Ledger {
    schema: u32,
    versions: Vec<Prior>,
}
struct Authority<'a> {
    scopes: &'a [&'a str],
    committed: &'a [&'a str],
    evidence: &'a [&'a str],
    ledger_sha256: &'a str,
}
pub struct AcquisitionInput<'a> {
    pub scope: &'a [u8],
    pub commit: &'a [u8],
    pub metadata: &'a [u8],
    pub evidence: &'a [u8],
    pub prior_ledger: &'a [u8],
}
#[derive(Debug, Eq, PartialEq)]
pub enum Hold {
    NoEnabledContentRights,
    InvalidScope,
    StaleScope,
    MissingCommittedMetadata,
    InvalidMetadata,
    MissingAcquisitionEvidence,
    IncompleteContent,
    InvalidPriorLedger,
    StaleGeneration,
    IdentityConflict,
    ExtractionConflict,
}
/// Private result, not a public corpus admission or permission to fetch.
#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct VersionObservation {
    source_key: String,
    identity_sha256: String,
    version_sha256: String,
    bodies_sha256: String,
    generation: u64,
    request_id: String,
    metadata_sha256: String,
    receipt_sha256: String,
    evidence_sha256: String,
    scope_sha256: String,
    prior_ledger_sha256: String,
    current_legal_status: &'static str,
}
#[derive(Debug, Eq, PartialEq)]
pub enum Outcome {
    Hold(Hold),
    Unchanged(Box<VersionObservation>),
    PreviouslySeen(Box<VersionObservation>),
    NewPrivate(Box<VersionObservation>),
    ChangedPrivate(Box<VersionObservation>),
}
fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn digest<T: Serialize>(value: &T) -> String {
    sha(&serde_json::to_vec(value).expect("fixed serializable values"))
}
fn checked<T: for<'de> Deserialize<'de>>(raw: &[u8], limit: usize) -> Option<T> {
    if raw.is_empty() || raw.len() > limit {
        return None;
    }
    serde_json::from_slice(raw).ok()
}
fn trusted(raw: &[u8], limit: usize, pins: &[&str]) -> bool {
    !raw.is_empty() && raw.len() <= limit && pins.contains(&sha(raw).as_str())
}
fn sane(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.len() <= max && !s.chars().any(char::is_control)
}
fn known_namespace(p: Provider) -> &'static str {
    match p {
        Provider::Government | Provider::GazetteRss => "chinhphu:",
        Provider::KhanhHoa => "congbaokhanhhoa:",
        Provider::Hue => "huegov:",
    }
}
fn id_valid(key: &str, p: Provider) -> Option<&str> {
    key.strip_prefix(known_namespace(p))
        .filter(|id| !id.is_empty() && id.len() <= 24 && id.bytes().all(|c| c.is_ascii_digit()))
}
fn url_safe(u: &str) -> bool {
    u.starts_with("https://")
        && u.len() <= 2048
        && !u.contains("..")
        && !u.contains('%')
        && !u.contains('#')
        && u.bytes()
            .all(|b| b.is_ascii_graphic() && !matches!(b, b'\\' | b'<' | b'>' | b'"' | b'\''))
}
fn scope_valid(s: &Scope) -> bool {
    let (portal, content) = match s.provider {
        Provider::Government | Provider::GazetteRss => (
            "https://vanban.chinhphu.vn/",
            "https://datafiles.chinhphu.vn/cpp/files/vbpq/",
        ),
        Provider::KhanhHoa => (
            "https://congbao.khanhhoa.gov.vn/noi-dung-van-ban/vanbanid/",
            "https://congbao.khanhhoa.gov.vn/Portals/0/FileVanBans/",
        ),
        Provider::Hue => (
            "https://hue.gov.vn/Trang-chu/He-thong-van-ban-phap-luat/doc/all/vb/",
            "https://hue.gov.vn/Portals/0/",
        ),
    };
    s.schema == 1
        && url_safe(&s.portal_prefix)
        && url_safe(&s.content_prefix)
        && s.portal_prefix.starts_with(portal)
        && s.content_prefix.starts_with(content)
        && s.portal_prefix.ends_with('/')
        && s.content_prefix.ends_with('/')
        && [
            &s.rights_review_sha256,
            &s.eligibility_sha256,
            &s.attribution_terms_sha256,
        ]
        .iter()
        .all(|h| hex_hash(h))
        && (1..=MAX_BODY).contains(&s.max_total_body_bytes)
        && s.expires_at_utc > s.approved_at_utc
        && s.expires_at_utc - s.approved_at_utc <= MAX_SCOPE_SECONDS
}
fn portal_matches(p: Provider, url: &str, id: &str) -> bool {
    match p {
        Provider::Government | Provider::GazetteRss => {
            let Some(query) = url
                .strip_prefix("https://vanban.chinhphu.vn/?")
                .or_else(|| url.strip_prefix("https://vanban.chinhphu.vn/default.aspx?"))
            else {
                return false;
            };
            let mut ids = query
                .split('&')
                .filter_map(|part| part.strip_prefix("docid="));
            ids.next() == Some(id)
                && ids.next().is_none()
                && query.split('&').any(|part| part == "pageid=27160")
        }
        Provider::KhanhHoa => {
            url == format!("https://congbao.khanhhoa.gov.vn/noi-dung-van-ban/vanbanid/{id}")
        }
        Provider::Hue => {
            url == format!(
                "https://hue.gov.vn/Trang-chu/He-thong-van-ban-phap-luat/doc/all/vb/{id}"
            )
        }
    }
}
fn metadata_valid(m: &Metadata, s: &Scope) -> bool {
    let Some(id) = id_valid(&m.source_key, s.provider) else {
        return false;
    };
    m.schema == 1
        && sane(&m.number, 200)
        && sane(&m.issuer, 300)
        && m.current_legal_status == "unknown"
        && url_safe(&m.portal_url)
        && m.portal_url.starts_with(&s.portal_prefix)
        && portal_matches(s.provider, &m.portal_url, id)
        && (1..=2).contains(&m.components.len())
        && m.components[0].component == Component::Main
        && (m.components.len() == 1 || m.components[1].component == Component::Annex)
        && m.components.iter().all(|c| {
            url_safe(&c.exact_url)
                && c.exact_url.starts_with(&s.content_prefix)
                && c.exact_url.to_ascii_lowercase().ends_with(".pdf")
        })
        && (m.components.len() == 1 || m.components[0].exact_url != m.components[1].exact_url)
}
fn valid_anchor(a: &str) -> bool {
    !a.is_empty()
        && a.len() <= 128
        && a.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}
fn components_complete(e: &Evidence, m: &Metadata, s: &Scope) -> bool {
    if e.components.len() != m.components.len() || e.sections.is_empty() || e.sections.len() > 4096
    {
        return false;
    }
    let mut body_total = 0u64;
    let mut anchors = BTreeSet::new();
    let mut body_hashes = BTreeSet::new();
    for (c, expected) in e.components.iter().zip(&m.components) {
        if c.component != expected.component
            || c.exact_url != expected.exact_url
            || !c.complete
            || !hex_hash(&c.body_sha256)
            || !hex_hash(&c.extraction_sha256)
            || !body_hashes.insert(&c.body_sha256)
            || c.body_bytes == 0
            || c.body_bytes > s.max_total_body_bytes
            || c.page_count == 0
            || c.page_count > 4096
        {
            return false;
        }
        body_total += c.body_bytes;
        if body_total > s.max_total_body_bytes {
            return false;
        }
        let mut pages = BTreeSet::new();
        let blanks: BTreeSet<_> = c.reviewed_blank_pages.iter().copied().collect();
        if blanks.len() != c.reviewed_blank_pages.len()
            || c.reviewed_blank_pages.windows(2).any(|w| w[0] >= w[1])
            || blanks.iter().any(|p| *p == 0 || *p > c.page_count)
        {
            return false;
        }
        for section in e.sections.iter().filter(|x| x.component == c.component) {
            if !valid_anchor(&section.anchor)
                || !anchors.insert(&section.anchor)
                || !hex_hash(&section.normalized_sha256)
                || section.physical_pages.is_empty()
                || section.physical_pages.windows(2).any(|w| w[0] >= w[1])
                || section
                    .physical_pages
                    .iter()
                    .any(|p| *p == 0 || *p > c.page_count || blanks.contains(p))
            {
                return false;
            }
            pages.extend(section.physical_pages.iter().copied());
        }
        if pages.is_empty() {
            return false;
        }
        pages.extend(blanks);
        if pages.len() != c.page_count as usize {
            return false;
        }
    }
    anchors.len() == e.sections.len()
}
/// Production no enabled scope/receipt/evidence/ledger authority. Never accept
/// caller-provided trust pins or confuse metadata GET with content rights.
pub fn compare_private(now_utc: u64, input: AcquisitionInput<'_>) -> Outcome {
    compare_inner(
        now_utc,
        input,
        Authority {
            scopes: &[],
            committed: &[],
            evidence: &[],
            ledger_sha256: "",
        },
    )
}
fn compare_inner(now: u64, i: AcquisitionInput<'_>, a: Authority<'_>) -> Outcome {
    use Hold::*;
    if a.scopes.is_empty() {
        return Outcome::Hold(NoEnabledContentRights);
    }
    if !trusted(i.scope, 8192, a.scopes) {
        return Outcome::Hold(InvalidScope);
    }
    let Some(s) = checked::<Scope>(i.scope, 8192) else {
        return Outcome::Hold(InvalidScope);
    };
    if !scope_valid(&s) {
        return Outcome::Hold(InvalidScope);
    }
    if now < s.approved_at_utc || now >= s.expires_at_utc {
        return Outcome::Hold(StaleScope);
    }
    if !trusted(i.commit, 8192, a.committed) {
        return Outcome::Hold(MissingCommittedMetadata);
    }
    let Some(c) = checked::<CommittedMetadata>(i.commit, 8192) else {
        return Outcome::Hold(MissingCommittedMetadata);
    };
    if c.status != "PrivateReceiptCommitted"
        || c.source != s.provider
        || c.generation == 0
        || c.generation >= 9_007_199_254_740_991
        || !hex_hash(&c.request_id)
        || !hex_hash(&c.receipt_sha256)
        || c.metadata_sha256 != sha(i.metadata)
    {
        return Outcome::Hold(MissingCommittedMetadata);
    }
    let Some(m) = checked::<Metadata>(i.metadata, MAX_METADATA) else {
        return Outcome::Hold(InvalidMetadata);
    };
    if !metadata_valid(&m, &s) {
        return Outcome::Hold(InvalidMetadata);
    }
    if !trusted(i.evidence, MAX_EVIDENCE, a.evidence) {
        return Outcome::Hold(MissingAcquisitionEvidence);
    }
    let Some(e) = checked::<Evidence>(i.evidence, MAX_EVIDENCE) else {
        return Outcome::Hold(MissingAcquisitionEvidence);
    };
    if e.schema != 1
        || e.scope_sha256 != sha(i.scope)
        || e.request_id != c.request_id
        || e.generation != c.generation
        || e.receipt_sha256 != c.receipt_sha256
        || e.metadata_sha256 != c.metadata_sha256
        || e.source_key != m.source_key
        || e.number != m.number
        || e.issuer != m.issuer
        || e.portal_url != m.portal_url
        || e.current_legal_status != "unknown"
        || !hex_hash(&e.parser_version_sha256)
        || !hex_hash(&e.verification_sha256)
    {
        return Outcome::Hold(MissingAcquisitionEvidence);
    }
    if !components_complete(&e, &m, &s) {
        return Outcome::Hold(IncompleteContent);
    }
    let identity = digest(&(&m.source_key, &m.number, &m.issuer, &m.portal_url));
    let bodies = digest(
        &e.components
            .iter()
            .map(|x| (&x.component, &x.body_sha256))
            .collect::<Vec<_>>(),
    );
    let version = digest(&(
        "private-source-version-v1",
        &identity,
        &bodies,
        e.components
            .iter()
            .map(|x| (&x.component, x.page_count, &x.reviewed_blank_pages))
            .collect::<Vec<_>>(),
        &e.sections,
    ));
    if !hex_hash(a.ledger_sha256) || sha(i.prior_ledger) != a.ledger_sha256 {
        return Outcome::Hold(InvalidPriorLedger);
    }
    let Some(l) = checked::<Ledger>(i.prior_ledger, MAX_EVIDENCE) else {
        return Outcome::Hold(InvalidPriorLedger);
    };
    if l.schema != 1 || l.versions.len() > MAX_LEDGER {
        return Outcome::Hold(InvalidPriorLedger);
    }
    let mut keys = BTreeSet::new();
    if l.versions.iter().any(|v| {
        !(id_valid(&v.source_key, Provider::Government).is_some()
            || id_valid(&v.source_key, Provider::KhanhHoa).is_some()
            || id_valid(&v.source_key, Provider::Hue).is_some())
            || v.generation == 0
            || v.generation >= 9_007_199_254_740_991
            || ![
                &v.identity_sha256,
                &v.version_sha256,
                &v.bodies_sha256,
                &v.evidence_sha256,
            ]
            .iter()
            .all(|x| hex_hash(x))
            || !keys.insert((&v.source_key, v.generation))
    }) {
        return Outcome::Hold(InvalidPriorLedger);
    }
    let prev: Vec<_> = l
        .versions
        .iter()
        .filter(|v| v.source_key == m.source_key)
        .collect();
    if prev.iter().any(|v| v.identity_sha256 != identity) {
        return Outcome::Hold(IdentityConflict);
    }
    if prev
        .iter()
        .any(|v| v.bodies_sha256 == bodies && v.version_sha256 != version)
    {
        return Outcome::Hold(ExtractionConflict);
    }
    let latest = prev.iter().max_by_key(|v| v.generation);
    if let Some(last) = latest {
        if c.generation < last.generation
            || (c.generation == last.generation
                && (version != last.version_sha256 || sha(i.evidence) != last.evidence_sha256))
        {
            return Outcome::Hold(StaleGeneration);
        }
    }
    if l.versions.len() >= MAX_LEDGER && latest.is_none_or(|v| v.generation != c.generation) {
        return Outcome::Hold(InvalidPriorLedger);
    }
    // A deduplicated observation carries the generation watermark/evidence
    // without creating another logical version or scheduling another AI job.
    let unchanged = latest.is_some_and(|last| last.version_sha256 == version);
    let previously_seen = prev.iter().any(|v| v.version_sha256 == version);
    let candidate = Box::new(VersionObservation {
        source_key: m.source_key,
        identity_sha256: identity,
        version_sha256: version,
        bodies_sha256: bodies,
        generation: c.generation,
        request_id: c.request_id,
        metadata_sha256: c.metadata_sha256,
        receipt_sha256: c.receipt_sha256,
        evidence_sha256: sha(i.evidence),
        scope_sha256: sha(i.scope),
        prior_ledger_sha256: a.ledger_sha256.to_owned(),
        current_legal_status: "unknown",
    });
    if unchanged {
        Outcome::Unchanged(candidate)
    } else if previously_seen {
        Outcome::PreviouslySeen(candidate)
    } else if prev.is_empty() {
        Outcome::NewPrivate(candidate)
    } else {
        Outcome::ChangedPrivate(candidate)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_acquisition_fixture() {
        fn b<T: Serialize>(x: &T) -> Vec<u8> {
            serde_json::to_vec(x).unwrap()
        }
        fn h(c: char) -> String {
            std::iter::repeat_n(c, 64).collect()
        }
        let now = 1000000;
        let s = Scope {
            schema: 1,
            provider: Provider::Government,
            portal_prefix: "https://vanban.chinhphu.vn/".into(),
            content_prefix: "https://datafiles.chinhphu.vn/cpp/files/vbpq/test-only/".into(),
            rights_review_sha256: h('a'),
            eligibility_sha256: h('b'),
            attribution_terms_sha256: h('c'),
            approved_at_utc: now - 100,
            expires_at_utc: now + 100,
            max_total_body_bytes: 1000,
        };
        let m = Metadata {
            schema: 1,
            source_key: "chinhphu:999999".into(),
            number: "SYNTHETIC".into(),
            issuer: "Fixture only".into(),
            portal_url: "https://vanban.chinhphu.vn/?docid=999999&pageid=27160".into(),
            current_legal_status: "unknown".into(),
            components: [Component::Main, Component::Annex]
                .iter()
                .enumerate()
                .map(|(n, k)| ExpectedComponent {
                    component: *k,
                    exact_url: format!("{}fixture{n}.pdf", s.content_prefix),
                })
                .collect(),
        };
        let sb = b(&s);
        let mb = b(&m);
        let mut c = CommittedMetadata {
            status: "PrivateReceiptCommitted".into(),
            request_id: h('d'),
            generation: 5,
            source: s.provider,
            receipt_sha256: h('e'),
            metadata_sha256: sha(&mb),
        };
        let mut e = Evidence {
            schema: 1,
            scope_sha256: sha(&sb),
            request_id: c.request_id.clone(),
            generation: c.generation,
            metadata_sha256: c.metadata_sha256.clone(),
            receipt_sha256: c.receipt_sha256.clone(),
            source_key: m.source_key.clone(),
            number: m.number.clone(),
            issuer: m.issuer.clone(),
            portal_url: m.portal_url.clone(),
            current_legal_status: "unknown".into(),
            parser_version_sha256: h('f'),
            verification_sha256: h('1'),
            components: m
                .components
                .iter()
                .enumerate()
                .map(|(n, k)| ComponentEvidence {
                    component: k.component,
                    exact_url: k.exact_url.clone(),
                    body_sha256: h(if n == 0 { '2' } else { '3' }),
                    body_bytes: 100,
                    page_count: 2,
                    reviewed_blank_pages: vec![2],
                    complete: true,
                    extraction_sha256: h('4'),
                })
                .collect(),
            sections: m
                .components
                .iter()
                .enumerate()
                .map(|(n, k)| SectionEvidence {
                    anchor: format!("d{n}"),
                    normalized_sha256: h('5'),
                    component: k.component,
                    physical_pages: vec![1],
                })
                .collect(),
        };
        let mut ledger = Ledger {
            schema: 1,
            versions: vec![],
        };
        let run = |c: &CommittedMetadata, e: &Evidence, l: &Ledger| {
            let cb = b(c);
            let eb = b(e);
            let lb = b(l);
            let sh = sha(&sb);
            let ch = sha(&cb);
            let eh = sha(&eb);
            let lh = sha(&lb);
            compare_inner(
                now,
                AcquisitionInput {
                    scope: &sb,
                    commit: &cb,
                    metadata: &mb,
                    evidence: &eb,
                    prior_ledger: &lb,
                },
                Authority {
                    scopes: &[&sh],
                    committed: &[&ch],
                    evidence: &[&eh],
                    ledger_sha256: &lh,
                },
            )
        };
        assert_eq!(
            compare_private(
                now,
                AcquisitionInput {
                    scope: &sb,
                    commit: b"",
                    metadata: &mb,
                    evidence: b"",
                    prior_ledger: b""
                }
            ),
            Outcome::Hold(Hold::NoEnabledContentRights)
        );
        let Outcome::NewPrivate(first) = run(&c, &e, &ledger) else {
            panic!("fixture rejected")
        };
        ledger.versions.push(Prior {
            source_key: first.source_key.clone(),
            identity_sha256: first.identity_sha256.clone(),
            version_sha256: first.version_sha256.clone(),
            bodies_sha256: first.bodies_sha256.clone(),
            generation: first.generation,
            evidence_sha256: first.evidence_sha256.clone(),
        });
        assert!(matches!(run(&c, &e, &ledger), Outcome::Unchanged(_)));
        e.components[1].complete = false;
        assert_eq!(run(&c, &e, &ledger), Outcome::Hold(Hold::IncompleteContent));
        e.components[1].complete = true;
        e.sections[1].physical_pages = vec![2];
        assert_eq!(run(&c, &e, &ledger), Outcome::Hold(Hold::IncompleteContent));
        e.sections[1].physical_pages = vec![1];
        e.sections[0].normalized_sha256 = h('6');
        assert_eq!(
            run(&c, &e, &ledger),
            Outcome::Hold(Hold::ExtractionConflict)
        );
        e.sections[0].normalized_sha256 = h('5');
        c.generation += 1;
        e.generation = c.generation;
        e.components[1].body_sha256 = h('7');
        let Outcome::ChangedPrivate(second) = run(&c, &e, &ledger) else {
            panic!("new bytes rejected")
        };
        ledger.versions.push(Prior {
            source_key: second.source_key.clone(),
            identity_sha256: second.identity_sha256.clone(),
            version_sha256: second.version_sha256.clone(),
            bodies_sha256: second.bodies_sha256.clone(),
            generation: second.generation,
            evidence_sha256: second.evidence_sha256.clone(),
        });
        c.generation += 1;
        e.generation = c.generation;
        e.components[1].body_sha256 = h('3');
        let Outcome::PreviouslySeen(observed) = run(&c, &e, &ledger) else {
            panic!("old version should dedup")
        };
        assert_eq!(observed.version_sha256, first.version_sha256);
        ledger.versions.push(Prior {
            source_key: observed.source_key.clone(),
            identity_sha256: observed.identity_sha256.clone(),
            version_sha256: observed.version_sha256.clone(),
            bodies_sha256: observed.bodies_sha256.clone(),
            generation: observed.generation,
            evidence_sha256: observed.evidence_sha256.clone(),
        });
        c.generation -= 1;
        e.generation = c.generation;
        assert_eq!(run(&c, &e, &ledger), Outcome::Hold(Hold::StaleGeneration));
        c.generation = 4;
        e.generation = c.generation;
        assert_eq!(run(&c, &e, &ledger), Outcome::Hold(Hold::StaleGeneration));
        c.generation = 8;
        e.generation = 8;
        ledger.versions[0].identity_sha256 = h('8');
        assert_eq!(run(&c, &e, &ledger), Outcome::Hold(Hold::IdentityConflict));
        c.metadata_sha256 = h('9');
        assert_eq!(
            run(&c, &e, &ledger),
            Outcome::Hold(Hold::MissingCommittedMetadata)
        );
    }
}
