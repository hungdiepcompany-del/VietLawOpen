//! Individually reviewed, hash-pinned corpus registry and reader. No generic corpus admission,
//! auto-fetching, live legal-status assertion, or AI invocation.
use crate::{
    audience::{Audience, AudienceTag},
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

const TT_DATA: &str = include_str!("../data/approved/tt-02-2025-tt-vpcp.json");
pub const APPROVED_DATA_SHA256: &str =
    "358354c9fa1f5f30f56c0efb2cfa4ff72d7d03697c4e73150234b6ab83d3bbee";
const ACK: &str = "Nguồn: Cục Thông tin và Truyền thông Chính phủ (www.chinhphu.vn)";
const ND301_DATA: &str = include_str!("../data/approved/nd-301-2026-nd-cp.json");
const ND301_DATA_SHA: &str = "24b5ce9d6977694e74c2e3163582c85be4f6a0505e0e571eb0f5489fe3e80cec";
const ND301_REVIEW: &str = include_str!("../data/evidence/nd301-provenance-review.json");
const ND301_REVIEW_SHA: &str = "e75101bfdb605d4b08e99c90abf32b31d3ed8920c155233be463cbcfe6bc23e4";
const ND301_BUNDLE_PIN: &str = "df3a13b3a9b55725856988cf2f460fc9d2629f25f2b4a2010cab2305e19b6cbf";
const L52_DATA: &str = include_str!("../data/approved/luat-52-2014-qh13.json");
const L52_DATA_SHA: &str = "45821250e72c233dea63f3ac514ad44d1541186c147cbf99a74520db41c3436c";
const L52_REVIEW: &str = include_str!("../data/evidence/l52-provenance-review.json");
const L52_REVIEW_SHA: &str = "2745ffc25f0cf90a2de206d18072c5ee1388dbd81304fdf72fd4c099f278f8e0";
const HUE21_DATA: &str = include_str!("../data/approved/hue-nq-21-2024-nq-hdnd.json");
const HUE21_DATA_SHA: &str = "27120fc319c8de7a9c67cc80830e65426b43b46693574e7fa39eff119565e9df";
const HUE35_DATA: &str = include_str!("../data/approved/hue-nq-35-2026-nq-hdnd.json");
const HUE35_DATA_SHA: &str = "da5dff3b1fa2a3d2a45d0320a41198317b060a4a48c72791935d06913974ed18";

const VBHN121_DATA: &str = include_str!("../data/approved/vbhn-121-2025-vpqh.json");
const VBHN121_DATA_SHA: &str = "383f53abeaf19e3160f23e9c7a1f31aac07e162730b6dbf8f2d5888606ed8023";
const VBHN121_REVIEW: &str = include_str!("../data/evidence/vbhn121-law81-provenance-review.json");
const VBHN121_REVIEW_SHA: &str = "b1e7b22f0ffce5c743d1d0ef584125a0354f33f6ef086dab6aab30911c78cbf8";

struct Spec {
    data: &'static str,
    sha: &'static str,
    pdf: &'static str,
    portal: &'static str,
    pdf_sha: &'static str,
    key: &'static str,
    number: &'static str,
    issuer: &'static str,
    date: &'static str,
    start: Option<&'static str>,
    slug: &'static str,
    kind: &'static str,
    pages: u32,
    reviewed_blank_pages: &'static [u32],
    sections: usize,
}
const SPECS: [Spec; 10] = [
    Spec {
        data: TT_DATA,
        sha: APPROVED_DATA_SHA256,
        pdf: "https://datafiles.chinhphu.vn/cpp/files/vbpq/2025/9/02-vpcp.signed.pdf",
        portal: "https://vanban.chinhphu.vn/?classid=1&docid=215203&orggroupid=2&pageid=27160",
        pdf_sha: "174a21aae77ab52a3b5aa6de5c7c95b45b81c956e104187c0775a381e60aa4b0",
        key: "chinhphu:215203",
        number: "02/2025/TT-VPCP",
        issuer: "Văn phòng Chính phủ",
        date: "2025-09-05",
        start: Some("2025-09-05"),
        slug: "tt-02-2025-tt-vpcp",
        kind: "Thông tư",
        pages: 13,
        reviewed_blank_pages: &[],
        sections: 41,
    },
    Spec {
        data: include_str!("../data/approved/nq-110-2025-ubtvqh15.json"),
        sha: "2dcbc3222e6927f3a15b40e6259c55a5d264a312f77712485cc895a851004f85",
        pdf: "https://datafiles.chinhphu.vn/cpp/files/vbpq/2025/11/nq110cuaubtvqh.pdf",
        portal: "https://vanban.chinhphu.vn/?docid=215927&pageid=27160",
        pdf_sha: "a3be08b853f05ce12a0a89ea392ae362b1f71184bb8cd22b05a345b67a6fe44a",
        key: "chinhphu:215927",
        number: "110/2025/UBTVQH15",
        issuer: "Ủy ban Thường vụ Quốc hội",
        date: "2025-10-17",
        start: Some("2026-01-01"),
        slug: "nq-110-2025-ubtvqh15",
        kind: "Nghị quyết",
        pages: 1,
        reviewed_blank_pages: &[],
        sections: 4,
    },
    Spec {
        data: include_str!("../data/approved/luat-43-2024-qh15.json"),
        sha: "e63c6ceb25497032c700421dda29ecaf0101972103551158605c18241806f3b2",
        pdf: "https://datafiles.chinhphu.vn/cpp/files/vbpq/2024/9/43-2024-qh15.pdf",
        portal: "https://vanban.chinhphu.vn/?docid=211201&pageid=27160",
        pdf_sha: "859d1f08a3a9fd5555ffc4396226cb2c86a4c48c6f577331cdd476071d2e00f4",
        key: "chinhphu:211201",
        number: "43/2024/QH15",
        issuer: "Quốc hội",
        date: "2024-06-29",
        start: Some("2024-08-01"),
        slug: "luat-43-2024-qh15",
        kind: "Luật",
        pages: 2,
        reviewed_blank_pages: &[],
        sections: 7,
    },
    Spec {
        data: include_str!("../data/approved/nghi-dinh-76-2024-nd-cp.json"),
        sha: "afeb4f16ff6f280728a2d2831c016358ed8994bfc331dddfb0ac7bfd871a85c2",
        pdf: "https://datafiles.chinhphu.vn/cpp/files/vbpq/2024/7/76-cp.signed.pdf",
        portal: "https://vanban.chinhphu.vn/?classid=1&docid=210543&orggroupid=2&pageid=27160",
        pdf_sha: "df1bf46267d805db185e1163335f40392fdc1fc120f710e38dcf9140916c8cab",
        key: "chinhphu:210543",
        number: "76/2024/NĐ-CP",
        issuer: "Chính phủ",
        date: "2024-07-01",
        start: Some("2024-07-01"),
        slug: "nghi-dinh-76-2024-nd-cp",
        kind: "Nghị định",
        pages: 3,
        reviewed_blank_pages: &[],
        sections: 6,
    },
    Spec {
        data: include_str!("../data/approved/tt-25-2025-tt-bnv.json"),
        sha: "e52793f08faf3525329a1e61ba166a9fbe7bb442050b0ad52d4228fb9813298d",
        pdf: "https://datafiles.chinhphu.vn/cpp/files/vbpq/2026/01/25-bnv.pdf",
        portal: "https://vanban.chinhphu.vn/?classid=1&docid=216423&orggroupid=4&pageid=27160",
        pdf_sha: "ee369a013cb1785493affdb354ed15ee0ab1606d5609e4866ea428ec7c82ee26",
        key: "chinhphu:216423",
        number: "25/2025/TT-BNV",
        issuer: "Bộ Nội vụ",
        date: "2025-12-29",
        start: Some("2026-01-01"),
        slug: "tt-25-2025-tt-bnv",
        kind: "Thông tư",
        pages: 2,
        reviewed_blank_pages: &[],
        sections: 5,
    },
    Spec {
        data: include_str!("../data/approved/nq-204-2025-qh15.json"),
        sha: "c80ff1e85eb706d93760438886a2b0faaf7aafea97575c0d5e6992c4a7713608",
        pdf: "https://datafiles.chinhphu.vn/cpp/files/vbpq/2025/6/204-qh15.signed.pdf",
        portal: "https://vanban.chinhphu.vn/?classid=1&docid=214209&pageid=27160",
        pdf_sha: "a90d18a8c64d77e4818d3f79ee80a944e18c24024b932f74750f8a391c769630",
        key: "chinhphu:214209",
        number: "204/2025/QH15",
        issuer: "Quốc hội",
        date: "2025-06-17",
        start: Some("2025-07-01"),
        slug: "nq-204-2025-qh15",
        kind: "Nghị quyết",
        pages: 1,
        reviewed_blank_pages: &[],
        sections: 4,
    },
    Spec {
        data: include_str!("../data/approved/tt-37-2026-tt-bnv.json"),
        sha: "2ed3d88b0c407e27f1ce71a51b83570ab42e519c75de75054412acadf760c973",
        pdf: "https://datafiles.chinhphu.vn/cpp/files/vbpq/2026/12/37-bnv.signed.pdf",
        portal: "https://vanban.chinhphu.vn/?classid=1&docid=220948&pageid=27160&typegroupid=6",
        pdf_sha: "ac39f7a6fa5d67f673e2015622a1ac58f54bd5cd28e09e282d388bdd1bf2a4e0",
        key: "chinhphu:220948",
        number: "37/2026/TT-BNV",
        issuer: "Bộ Nội vụ",
        date: "2026-12-29",
        start: Some("2027-03-01"),
        slug: "tt-37-2026-tt-bnv",
        kind: "Thông tư",
        pages: 3,
        reviewed_blank_pages: &[],
        sections: 5,
    },
    Spec {
        data: include_str!("../data/approved/kh-03-2026-nq-hdnd.json"),
        sha: "9377f1004161a3f89c9034a4c58f843106a6c8f3cd4ddfec25244d642aa41668",
        pdf: "https://congbao.khanhhoa.gov.vn/Portals/0/FileVanBans/03_2026_NQ_H%C4%90ND.signed.pdf",
        portal: "https://congbao.khanhhoa.gov.vn/noi-dung-van-ban/vanbanid/23058",
        pdf_sha: "20c926c24f4fb38d4c08bda001d6d0386cb0ecf4c4012bc33910a87f49e0f5fe",
        key: "congbaokhanhhoa:23058",
        number: "03/2026/NQ-HĐND",
        issuer: "Hội đồng nhân dân tỉnh Khánh Hòa",
        date: "2026-01-16",
        start: Some("2026-01-26"),
        slug: "kh-03-2026-nq-hdnd",
        kind: "Nghị quyết",
        pages: 3,
        reviewed_blank_pages: &[],
        sections: 5,
    },
    Spec {
        data: include_str!("../data/approved/tt-47-2019-tt-btc.json"),
        sha: "31972bf2693a37c5a76c5c26d261c1714b9b64310cc4b9e051112122edb708ac",
        pdf: "https://datafiles.chinhphu.vn/cpp/files/vbpq/2019/08/47-btc.signed.pdf",
        portal: "https://vanban.chinhphu.vn/?docid=197642&pageid=27160",
        pdf_sha: "b44a90765d7b8cbea1294299701a4a6337959d3605e5506203f2c7ef89b2c73f",
        key: "chinhphu:197642",
        number: "47/2019/TT-BTC",
        issuer: "Bộ Tài chính",
        date: "2019-08-05",
        start: Some("2019-09-20"),
        slug: "tt-47-2019-tt-btc",
        kind: "Thông tư",
        pages: 5,
        reviewed_blank_pages: &[],
        sections: 12,
    },
    Spec {
        data: include_str!("../data/approved/tt-130-2017-tt-btc.json"),
        sha: "cbe05ef892628a9a68a767f71428643669fa175fc8cf791d566d5dfe0fba626e",
        pdf: "https://datafiles.chinhphu.vn/cpp/files/vbpq/2018/03/130-btc.signed.pdf",
        portal: "https://chinhphu.vn/default.aspx?docid=193144&pageid=27160",
        pdf_sha: "70790a410002cc3b9f1ad1c40e3ab448d658a54e81da9a7e0172342a2a711a41",
        key: "chinhphu:193144",
        number: "130/2017/TT-BTC",
        issuer: "Bộ Tài chính",
        date: "2017-12-04",
        start: Some("2018-01-20"),
        slug: "tt-130-2017-tt-btc",
        kind: "Thông tư",
        pages: 4,
        reviewed_blank_pages: &[4],
        sections: 6,
    },
];
// One exact source and its independent review only; no wider provider grant.
const L52_SPEC: Spec = Spec {
    data: L52_DATA,
    sha: L52_DATA_SHA,
    pdf: "https://datafiles.chinhphu.vn/cpp/files/vbpq/2014/08/52_honnhan_gd.signed.pdf",
    portal: "https://vanban.chinhphu.vn/?classid=1&docid=175351&pageid=27160&typegroupid=3",
    pdf_sha: "5c8b6404a81129b5f90b9ff2cfb96701a178a81aacb86c12e9126a3a3abc87c1",
    key: "chinhphu:175351",
    number: "52/2014/QH13",
    issuer: "Quốc hội",
    date: "2014-06-19",
    start: Some("2015-01-01"),
    slug: "luat-52-2014-qh13",
    kind: "Luật",
    pages: 43,
    reviewed_blank_pages: &[],
    sections: 151,
};
const VBHN121_SPEC: Spec = Spec {
    data: VBHN121_DATA,
    sha: VBHN121_DATA_SHA,
    pdf: "https://datafiles.chinhphu.vn/cpp/files/vbpq/2025/9/121-vbhn-vpqh.pdf",
    portal: "https://vanban.chinhphu.vn/?docid=215244&pageid=27160",
    pdf_sha: "c73259c908b0b39e601b1986782b3629a8b96fb4a457ac0370f1aadb378689f8",
    key: "chinhphu:215244",
    number: "121/VBHN-VPQH",
    issuer: "Văn phòng Quốc hội",
    date: "2025-08-27",
    start: None,
    slug: "vbhn-121-2025-vpqh",
    kind: "Văn bản hợp nhất",
    pages: 40,
    reviewed_blank_pages: &[],
    sections: 156,
};
const HUE21_SPEC: Spec = Spec {
    data: HUE21_DATA,
    sha: HUE21_DATA_SHA,
    pdf: "https://hue.gov.vn/Portals/0/VBPL/Nam2024/T11/000.00.00.K57-21-2024-NQ-HDND-2024-PL1.pdf",
    portal: "https://hue.gov.vn/Trang-chu/He-thong-van-ban-phap-luat/doc/all/vb/45261",
    pdf_sha: "6135d9556a8e19105fba4c4980903db04aafa1ca2c1fa39246d743a5a59f5ac7",
    key: "huegov:45261",
    number: "21/2024/NQ-HĐND",
    issuer: "Hội đồng nhân dân tỉnh Thừa Thiên Huế",
    date: "2024-11-15",
    start: Some("2024-11-25"),
    slug: "hue-nq-21-2024-nq-hdnd",
    kind: "Nghị quyết",
    pages: 3,
    reviewed_blank_pages: &[],
    sections: 8,
};
const HUE35_SPEC: Spec = Spec {
    data: HUE35_DATA,
    sha: HUE35_DATA_SHA,
    pdf: "https://hue.gov.vn/Portals/0/Uploads/VBPL/Nam2026/Thang8/000.00.00.K57-35-2026-NQ-HDND-2026-PL1.pdf",
    portal: "https://hue.gov.vn/Trang-chu/He-thong-van-ban-phap-luat/doc/all/vb/63048",
    pdf_sha: "79b9eaa42c951200aca89c5d97378b55179018f3e91cde1704186df11bb9ee68",
    key: "huegov:63048",
    number: "35/2026/NQ-HĐND",
    issuer: "Hội đồng nhân dân thành phố Huế",
    date: "2026-08-20",
    start: Some("2026-09-01"),
    slug: "hue-nq-35-2026-nq-hdnd",
    kind: "Nghị quyết",
    pages: 2,
    reviewed_blank_pages: &[],
    sections: 8,
};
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
struct BundleRecord {
    schema_version: u32,
    document: DocumentText,
    source_bundle: crate::source_bundle::SourceBundle,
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
    pub(crate) audiences: BTreeSet<Audience>,
    pub(crate) audience_evidence: Vec<AudienceTag>,
    pub(crate) route: String,
    pub(crate) kind: String,
    pub(crate) page_count: u32,
}
impl VerifiedReaderDocument {
    /// Read-only identity/provenance for private offline review queues; never admission.
    pub fn corpus_document(&self) -> &CorpusDocument {
        &self.document
    }
    /// Exact component-relative physical pages; never concatenate PDF pages.
    /// Legacy documents keep their single-file location and source-proof path.
    pub fn component_pages(&self, anchor: &str) -> Option<(&str, &str, &[u32])> {
        let bundle = self.document.source_bundle()?;
        let a = bundle.anchors.iter().find(|a| a.anchor == anchor)?;
        let (url, sha) = self.document.section_source(anchor)?;
        Some((url, sha, &a.pages))
    }
}
pub fn sha256(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(64);
    for b in Sha256::digest(bytes) {
        write!(&mut out, "{b:02x}").expect("String");
    }
    out
}

/// Exact digest admission is deliberately per reviewed source version, not a general
/// approval API. Any changed text or metadata must be reviewed separately.
pub fn load_reviewed() -> Result<VerifiedReaderDocument, CorpusError> {
    load_exact(&SPECS[0], SPECS[0].data)
}
pub fn load_registry() -> Result<Vec<VerifiedReaderDocument>, CorpusError> {
    let mut docs = SPECS
        .iter()
        .map(|s| load_exact(s, s.data))
        .collect::<Result<Vec<_>, _>>()?;
    docs.push(load_nd301_exact(ND301_DATA, ND301_REVIEW)?);
    docs.push(load_l52_exact(L52_DATA, L52_REVIEW)?);
    let hue21 = load_exact(&HUE21_SPEC, HUE21_DATA)?;
    let hue35 = load_exact(&HUE35_SPEC, HUE35_DATA)?;
    crate::hue_source_relations::verify_pair(&hue21, &hue35)?;
    docs.push(hue21);
    docs.push(hue35);
    let consolidation = load_vbhn121_exact(VBHN121_DATA, VBHN121_REVIEW)?;
    docs.push(consolidation);

    let mut ids = BTreeSet::new();
    let mut routes = BTreeSet::new();
    if docs
        .iter()
        .any(|d| !ids.insert(&d.document.text().doc_key) || !routes.insert(&d.route))
    {
        return Err(CorpusError("duplicate reviewed source"));
    }
    Ok(docs)
}
fn parse_audience(name: &str) -> Option<Audience> {
    match name {
        "family" => Some(Audience::Family),
        "business" => Some(Audience::Business),
        "employment" => Some(Audience::Employment),
        "accounting-tax" => Some(Audience::AccountingTax),
        "land-construction" => Some(Audience::LandConstruction),
        "public-administration" => Some(Audience::PublicAdministration),
        _ => None,
    }
}
/// Sole approved multi-component source. Exact independently reviewed record,
/// receipt and component manifest pins; never use generic source admission.
fn load_nd301_exact(input: &str, review: &str) -> Result<VerifiedReaderDocument, CorpusError> {
    use crate::source_bundle::Component::{Annex, Main};
    if sha256(input.as_bytes()) != ND301_DATA_SHA || sha256(review.as_bytes()) != ND301_REVIEW_SHA {
        return Err(CorpusError(
            "reviewed NĐ301 record or receipt digest mismatch",
        ));
    }
    let record: BundleRecord =
        serde_json::from_str(input).map_err(|_| CorpusError("NĐ301 source schema"))?;
    let b = &record.source_bundle;
    if record.schema_version != 2
        || record.source_review != "plain-normalized-text-reviewed-2026-12-30-multicomponent"
        || record.current_legal_status != "unknown"
        || record.document.doc_key != "chinhphu:219043"
        || record.document.number != "301/2026/NĐ-CP"
        || record.document.issuer != "Chính phủ"
        || record.document.issued_on.as_deref() != Some("2026-07-30")
        || record.document.stated_effective_on.as_deref() != Some("2026-09-01")
        || record.document.sections.len() != 32
        || b.portal_url
            != "https://vanban.chinhphu.vn/?classid=1&docid=219043&pageid=27160&typegroupid=4"
        || b.attribution != ACK
        || b.components.len() != 2
        || b.components[0].component != Main
        || b.components[0].exact_url
            != "https://datafiles.chinhphu.vn/cpp/files/vbpq/2026/7/301_2026_nd-cp_30072026_3-signed.signed.pdf"
        || b.components[0].pdf_sha256
            != "ad5cf70c3cd44eab9da8e15405f68c7f9e8444b3071b27d640762f0a17006734"
        || b.components[0].page_count != 16
        || !b.components[0].blank_pages.is_empty()
        || b.components[1].component != Annex
        || b.components[1].exact_url
            != "https://datafiles.chinhphu.vn/cpp/files/vbpq/2026/7/301_2026_nd-cp_30072026_5-signed.pdf"
        || b.components[1].pdf_sha256
            != "f986ea3b4eba555a1adc548bfe408f00f82aef27327993fa91b4829fa210d76e"
        || b.components[1].page_count != 10
        || !b.components[1].blank_pages.is_empty()
        || record.coverage_note.trim().is_empty()
        || record.normalization_caveats.is_empty()
        || record.metadata_conflict.trim().is_empty()
        || record.signature_note.trim().is_empty()
    {
        return Err(CorpusError(
            "NĐ301 exact approved identity or coverage mismatch",
        ));
    }
    let document = CorpusDocument::official_bundle_intake(
        record.document,
        b,
        ND301_BUNDLE_PIN,
        review.as_bytes(),
    )?;
    let mut location = BTreeMap::new();
    for a in &b.anchors {
        let label = match a.component {
            Main => "Văn bản chính",
            Annex => "Phụ lục",
        };
        let numbers = a
            .pages
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        location.insert(a.anchor.clone(), format!("{label} · Trang PDF {numbers}"));
    }
    let mut audiences = BTreeSet::new();
    let mut audience_evidence = Vec::new();
    for tag in record.audience_tags {
        let audience =
            parse_audience(&tag.audience).ok_or(CorpusError("unknown NĐ301 audience tag"))?;
        if tag.rationale.trim().is_empty()
            || !document
                .section(&tag.anchor)
                .is_some_and(|s| !tag.exact_quote.is_empty() && s.text.contains(&tag.exact_quote))
        {
            return Err(CorpusError("NĐ301 audience evidence mismatch"));
        }
        audiences.insert(audience);
        audience_evidence.push(AudienceTag {
            audience,
            anchor: tag.anchor,
            exact_quote: tag.exact_quote,
            rationale: tag.rationale,
        });
    }
    if audiences != BTreeSet::from([Audience::Family, Audience::PublicAdministration]) {
        return Err(CorpusError("NĐ301 exact audience coverage mismatch"));
    }
    Ok(VerifiedReaderDocument {
        document,
        location,
        coverage_note: record.coverage_note,
        caveats: record.normalization_caveats,
        metadata_conflict: record.metadata_conflict,
        signature_note: record.signature_note,
        audiences,
        audience_evidence,
        route: "/documents/nghi-dinh-301-2026-nd-cp/".into(),
        kind: "Nghị định".into(),
        page_count: 26,
    })
}
fn load_l52_exact(input: &str, review: &str) -> Result<VerifiedReaderDocument, CorpusError> {
    if sha256(review.as_bytes()) != L52_REVIEW_SHA {
        return Err(CorpusError("law52 review receipt digest"));
    }
    let evidence: serde_json::Value =
        serde_json::from_str(review).map_err(|_| CorpusError("law52 review receipt schema"))?;
    if evidence["source_doc_key"] != L52_SPEC.key
        || evidence["approved_record_sha256"] != L52_DATA_SHA
        || evidence["primary_signed_pdf_sha256"] != L52_SPEC.pdf_sha
        || evidence["whole_original"] != true
        || evidence["physical_pages"] != 43
        || evidence["articles"] != 133
        || evidence["sections"] != 151
        || evidence["current_status"] != "unknown"
        || evidence["clipped_source_corroboration"]["alternate_pdf_bytes_verified"] != false
        || evidence["clipped_source_corroboration"]["alternate_pdf_signature_verified"] != false
        || evidence["version_metadata_links"]["not_current_consolidation"] != true
    {
        return Err(CorpusError(
            "law52 reviewed source or corroboration identity",
        ));
    }
    let d = load_exact(&L52_SPEC, input)?;
    let articles: Vec<_> = d
        .document
        .text()
        .sections
        .iter()
        .filter(|s| s.anchor.starts_with('d'))
        .map(|s| s.anchor.as_str())
        .collect();
    if articles.len() != 133
        || articles
            .iter()
            .zip(1..=133)
            .any(|(a, n)| *a != format!("d{n}"))
    {
        return Err(CorpusError("law52 incomplete articles"));
    }
    Ok(d)
}
/// Separate consolidation, not a replacement of the original or a new enactment.
fn load_vbhn121_exact(input: &str, review: &str) -> Result<VerifiedReaderDocument, CorpusError> {
    if sha256(review.as_bytes()) != VBHN121_REVIEW_SHA {
        return Err(CorpusError("consolidation review digest"));
    }
    let r: serde_json::Value =
        serde_json::from_str(review).map_err(|_| CorpusError("consolidation review schema"))?;
    if r["source_doc_key"] != VBHN121_SPEC.key
        || r["approved_record_sha256"] != VBHN121_DATA_SHA
        || r["official_pdf_sha256"] != VBHN121_SPEC.pdf_sha
        || r["physical_pages"] != 40
        || r["article_count"] != 133
        || r["section_count"] != 156
        || r["scan_page"] != 40
        || r["original_not_grafted"] != true
        || !r["own_stated_effective_on"].is_null()
        || r["current_legal_status"] != "unknown"
        || r["law81"]["source_doc_key"] != "chinhphu:214577"
        || r["law81"]["source_scope"] != "Điều 2 khoản 13"
        || r["law81"]["source_page"] != 25
        || r["law81"]["official_pdf_sha256"]
            != "8dde2d587feabb8ec6431f1399c18c1671c6bd88cd15ebdfa885d8e0a60a087a"
        || r["law81"]["target"] != "52/2014/QH13 Điều 123 khoản 3"
        || r["law81"]["stated_commencement"] != "2025-07-01"
        || r["law81"]["full_document_admitted"] != false
    {
        return Err(CorpusError("consolidation receipt scope"));
    }
    let d = load_exact(&VBHN121_SPEC, input)?;
    let articles: Vec<_> = d
        .document
        .text()
        .sections
        .iter()
        .filter_map(|s| s.anchor.strip_prefix('d')?.parse::<u32>().ok())
        .collect();
    if articles != (1..=133).collect::<Vec<_>>()
        || d.location["footnote-1"] != "Trang PDF 1"
        || d.location["note2"] != "Trang PDF 37"
        || d.location["note3"] != "Trang PDF 39"
        || d.location["d132"] != "Trang PDF 40"
        || d.location["d133"] != "Trang PDF 40"
        || !d
            .document
            .section("d123")
            .is_some_and(|s| s.text.contains("Tòa án nhân dân khu vực[2]"))
        || !d.document.section("note2").is_some_and(|s| {
            s.text.contains("Tòa án nhân dân cấp huyện")
                && s.text.contains("Tòa án nhân dân khu vực")
        })
    {
        return Err(CorpusError("consolidation incomplete scope"));
    }
    Ok(d)
}

fn load_exact(spec: &Spec, input: &str) -> Result<VerifiedReaderDocument, CorpusError> {
    if sha256(input.as_bytes()) != spec.sha {
        return Err(CorpusError("reviewed source digest mismatch"));
    }
    let record: Record =
        serde_json::from_str(input).map_err(|_| CorpusError("reviewed source schema"))?;
    let p = &record.source_proof;
    if record.schema_version != 1
        || record.source_review != "plain-normalized-text-reviewed-2026-12-30"
        || record.current_legal_status != "unknown"
        || p.portal_url != spec.portal
        || p.signed_pdf_url != spec.pdf
        || p.pdf_sha256 != spec.pdf_sha
        || p.attribution
            != match spec.key {
                "congbaokhanhhoa:23058" => {
                    "Nguồn: Công báo Khánh Hòa (congbao.khanhhoa.gov.vn), Hội đồng nhân dân tỉnh Khánh Hòa"
                }
                "huegov:45261" => {
                    "Nguồn: Cổng thông tin điện tử Thành phố Huế (hue.gov.vn), Hội đồng nhân dân tỉnh Thừa Thiên Huế"
                }
                "huegov:63048" => {
                    "Nguồn: Cổng thông tin điện tử Thành phố Huế (hue.gov.vn), Hội đồng nhân dân thành phố Huế"
                }
                _ => ACK,
            }
        || record.document.doc_key != spec.key
        || record.document.number != spec.number
        || record.document.issuer != spec.issuer
        || record.document.issued_on.as_deref() != Some(spec.date)
        || record.document.stated_effective_on.as_deref() != spec.start
        || record.document.sections.len() != spec.sections
        || record.source_locations.len() != spec.sections
        || record.normalization_caveats.is_empty()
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
            || loc.pdf_pages.iter().any(|n| !(1..=spec.pages).contains(n))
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
    // Blank pages must be individually reviewed and pinned in the exact Spec;
    // never attribute text to a blank page or silently skip another page.
    let blank: BTreeSet<_> = spec.reviewed_blank_pages.iter().copied().collect();
    if blank.len() != spec.reviewed_blank_pages.len()
        || blank.iter().any(|p| !(1..=spec.pages).contains(p))
        || !pages.is_disjoint(&blank)
    {
        return Err(CorpusError("invalid reviewed blank page coverage"));
    }
    pages.extend(blank);
    if pages != (1..=spec.pages).collect() {
        return Err(CorpusError("missing pages"));
    }
    let mut audiences = BTreeSet::new();
    let mut audience_evidence = Vec::new();
    for tag in record.audience_tags {
        let audience = parse_audience(&tag.audience).ok_or(CorpusError("unknown audience tag"))?;
        if tag.rationale.trim().is_empty()
            || !document
                .section(&tag.anchor)
                .is_some_and(|s| !tag.exact_quote.is_empty() && s.text.contains(&tag.exact_quote))
        {
            return Err(CorpusError("category evidence mismatch"));
        }
        audiences.insert(audience);
        audience_evidence.push(AudienceTag {
            audience,
            anchor: tag.anchor,
            exact_quote: tag.exact_quote,
            rationale: tag.rationale,
        });
    }
    if audiences.is_empty() {
        return Err(CorpusError("reviewed category missing"));
    }
    let (coverage_note, caveats, metadata_conflict, signature_note) = if spec.key
        == "chinhphu:215203"
    {
        (record.coverage_note.replace("tại source_proof.signed_pdf_url khi cần.","bằng liên kết bên dưới khi cần."),
 vec!["Quốc hiệu chuẩn hóa dấu: CỘNG HÒA; bản quét có thể viết CỘNG HOÀ.".into(),
 "Tiêu đề/ngày phụ lục ở trang 8 có dấu đóng chồng, một số ký tự chưa thể xác nhận chắc chắn. Đối chiếu PDF gốc.".into(),
 "Dấu chấm điền mẫu chuẩn hóa thành dấu ba chấm; ô bảng biểu diễn bằng tab, bố cục tuyến tính. Không tái tạo con dấu, chữ ký hay đồ họa.".into()],
 "Bản ký và trang Chính phủ ghi ngày 05/09/2025; trang Công báo từng hiển thị 31/03/2017 bất thường. Dùng ngày trong bản ký và Điều 9 khoản 1 cho ngày ban hành và ngày hiệu lực ghi trên văn bản; không kết luận còn hiệu lực hiện tại.".into(),
 "Kiểm tra tính toàn vẹn nội dung chữ ký PDF: hợp lệ; người ký ghi Trần Văn Sơn. Chưa xác minh chuỗi tin cậy của chứng thư.".into())
    } else {
        (
            record.coverage_note,
            record.normalization_caveats,
            record.metadata_conflict,
            record.signature_note,
        )
    };
    Ok(VerifiedReaderDocument {
        document,
        location,
        coverage_note,
        caveats,
        metadata_conflict,
        signature_note,
        audiences,
        audience_evidence,
        route: format!("/documents/{}/", spec.slug),
        kind: spec.kind.into(),
        page_count: spec.pages,
    })
}
/// Content identifier of the exact admitted release; never include local/private files.
pub fn release_id() -> String {
    let ordered = SPECS
        .iter()
        .map(|s| s.sha)
        .chain([
            ND301_DATA_SHA,
            ND301_REVIEW_SHA,
            L52_DATA_SHA,
            L52_REVIEW_SHA,
            HUE21_DATA_SHA,
            HUE35_DATA_SHA,
            crate::hue_source_relations::REVIEW_SHA,
            VBHN121_DATA_SHA,
            VBHN121_REVIEW_SHA,
        ])
        .collect::<Vec<_>>()
        .join("|");
    sha256(format!("vietlaw-reader-v2|{ordered}").as_bytes())
}
pub fn pages() -> Result<BTreeMap<String, String>, CorpusError> {
    pages_with_review(None)
}
/// Release-controller entry point; no public input is treated as a trusted pin.
pub fn pages_with_review(
    review: Option<&crate::reviewed_summary::ReviewedSectionSummary>,
) -> Result<BTreeMap<String, String>, CorpusError> {
    let docs = load_registry()?;
    let release = match review.filter(|r| docs.iter().any(|doc| r.matches_document(&doc.document)))
    {
        Some(r) => sha256(
            format!(
                "reviewed-reader-v1|{}|{}|{}",
                release_id(),
                r.receipt_sha256(),
                r.review_sha256()
            )
            .as_bytes(),
        ),
        None => release_id(),
    };
    let index = crate::search_view::build_registry_client_index(&release, &docs)
        .map_err(|_| CorpusError("search index generation failed"))?;
    let index_sha = sha256(index.as_bytes());
    let metadata = crate::search_view::build_metadata_index(&index)
        .map_err(|_| CorpusError("metadata index generation failed"))?;
    let metadata_sha = sha256(metadata.as_bytes());
    let mut out = BTreeMap::new();
    if sha256(crate::reader_view::STYLES.as_bytes()) != crate::reader_view::STYLE_SHA256 {
        return Err(CorpusError("reader stylesheet digest mismatch"));
    }
    out.insert(
        crate::reader_view::STYLE_PATH.into(),
        crate::reader_view::STYLES.into(),
    );
    out.insert(
        "index.html".into(),
        crate::reader_view::render_catalog_with_review(
            &docs,
            Audience::All,
            &release,
            &index_sha,
            &metadata_sha,
            review,
        )?,
    );
    for facet in Audience::ALL {
        out.insert(
            format!("catalog/{}/index.html", facet.slug()),
            crate::reader_view::render_catalog_with_review(
                &docs,
                facet,
                &release,
                &index_sha,
                &metadata_sha,
                review,
            )?,
        );
    }
    for doc in &docs {
        out.insert(
            format!("{}index.html", doc.route.trim_start_matches('/')),
            crate::reader_view::render_document_with_review(doc, review)?,
        );
    }
    out.insert("search-index.json".into(), index);
    out.insert("search-metadata.json".into(), metadata);
    out.insert(
        "reader-search.js".into(),
        crate::search_view::SEARCH_SCRIPT.into(),
    );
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
    build_reader_with_review(out, None)
}
pub fn build_reader_with_review(
    out: &Path,
    review: Option<&crate::reviewed_summary::ReviewedSectionSummary>,
) -> io::Result<Vec<Artifact>> {
    let expected = pages_with_review(review).map_err(io::Error::other)?;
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
        assert_eq!(
            d.document.source_proof().unwrap().pdf_sha256,
            SPECS[0].pdf_sha
        );
        assert!(load_exact(&SPECS[0], &TT_DATA.replace("2025-09-05", "2017-03-31")).is_err());
        let docs = load_registry().unwrap();
        assert_eq!(docs.len(), 15);
        assert_eq!(
            docs.iter()
                .map(|d| d.document.text().sections.len())
                .sum::<usize>(),
            450
        );
    }
    #[test]
    fn historical_source_blank_page_is_explicit_and_never_attributed_text() {
        let spec = SPECS.iter().find(|s| s.key == "chinhphu:193144").unwrap();
        assert_eq!(spec.reviewed_blank_pages, &[4]);
        let d = load_exact(spec, spec.data).unwrap();
        assert_eq!(d.page_count, 4);
        assert!(d.coverage_note.contains("trang 4 trắng"));
        assert!(d.location.values().all(|loc| !loc.ends_with("4")));
        // A changed page mapping is not the reviewed exact bytes.
        let mut changed: serde_json::Value = serde_json::from_str(spec.data).unwrap();
        changed["source_locations"]["signature"]["pdf_pages"] = serde_json::json!([4]);
        let bad = serde_json::to_string(&changed).unwrap();
        assert_ne!(bad, spec.data);
        assert!(load_exact(spec, &bad).is_err());
    }
    #[test]
    fn exact_l52_all_articles_original_and_corroboration_fail_closed() {
        let d = load_l52_exact(L52_DATA, L52_REVIEW).unwrap();
        assert_eq!(d.page_count, 43);
        assert_eq!(d.document.text().sections.len(), 151);
        assert!(d.coverage_note.contains("bản lịch sử"));
        assert!(
            d.caveats
                .iter()
                .any(|c| c.contains("Điều 5") && c.contains("Điều 34") && c.contains("503"))
        );
        assert_eq!(
            d.document.source_proof().unwrap().pdf_sha256,
            L52_SPEC.pdf_sha
        );
        assert_eq!(d.location["d9"], "Trang PDF 6");
        assert!(
            load_l52_exact(
                &L52_DATA.replace("tố tụng dân sự", "tổ tụng dân sự"),
                L52_REVIEW
            )
            .is_err()
        );
        assert!(
            load_l52_exact(
                L52_DATA,
                &L52_REVIEW.replace(
                    "alternate_pdf_bytes_verified\": false",
                    "alternate_pdf_bytes_verified\": true"
                )
            )
            .is_err()
        );
    }
    #[test]
    fn exact_vbhn121_separate_consolidation_fail_closed() {
        let doc = load_vbhn121_exact(VBHN121_DATA, VBHN121_REVIEW).unwrap();
        assert!(doc.document.text().stated_effective_on.is_none());
        assert_eq!(doc.document.text().sections.len(), 156);
        assert!(
            load_vbhn121_exact(
                &VBHN121_DATA.replace("khu vực[2]", "cấp huyện[2]"),
                VBHN121_REVIEW
            )
            .is_err()
        );
        assert!(
            load_vbhn121_exact(
                VBHN121_DATA,
                &VBHN121_REVIEW.replace("2025-07-01", "2025-08-27")
            )
            .is_err()
        );
        let original = load_l52_exact(L52_DATA, L52_REVIEW).unwrap();
        assert!(
            original
                .document
                .section("d123")
                .unwrap()
                .text
                .contains("Tòa án nhân dân cấp huyện")
        );
        assert_ne!(
            original.document.source_proof().unwrap().pdf_sha256,
            doc.document.source_proof().unwrap().pdf_sha256
        );
    }

    #[test]
    fn exact_nd301_both_components_and_receipt_fail_closed() {
        let d = load_nd301_exact(ND301_DATA, ND301_REVIEW).unwrap();
        assert!(d.document.source_proof().is_none());
        assert_eq!(d.document.text().sections.len(), 32);
        let b = d.document.source_bundle().unwrap();
        assert_eq!(b.version_digest().unwrap(), ND301_BUNDLE_PIN);
        let (main, main_sha, p) = d.component_pages("d6").unwrap();
        assert_eq!(
            (main, main_sha, p),
            (
                b.components[0].exact_url.as_str(),
                b.components[0].pdf_sha256.as_str(),
                &[4, 5, 6, 7][..]
            )
        );
        let (annex, annex_sha, p) = d.component_pages("annex-p02").unwrap();
        assert_eq!(
            (annex, annex_sha, p),
            (
                b.components[1].exact_url.as_str(),
                b.components[1].pdf_sha256.as_str(),
                &[2][..]
            )
        );
        assert!(load_nd301_exact(&ND301_DATA.replace("2027", "2028"), ND301_REVIEW).is_err());
        assert!(load_nd301_exact(ND301_DATA, &format!("{ND301_REVIEW} ")).is_err());
    }
    #[test]
    fn output_reader_has_all_anchors_and_caveats() {
        let docs = load_registry().unwrap();
        let p = pages().unwrap();
        assert_eq!(p.len(), 27);
        for d in docs {
            let h = &p[&format!("{}index.html", d.route.trim_start_matches('/'))];
            for s in &d.document.text().sections {
                assert!(
                    h.contains(&format!("id=\"{}\"", s.anchor)),
                    "missing {}",
                    s.anchor
                );
            }
            if let Some(proof) = d.document.source_proof() {
                assert!(h.contains(&proof.signed_pdf_url));
            } else {
                let bundle = d.document.source_bundle().unwrap();
                for c in &bundle.components {
                    assert!(h.contains(&c.exact_url) && h.contains(&c.pdf_sha256));
                }
            }
            assert!(
                h.contains(d.document.attribution())
                    && h.contains("Chưa xác minh")
                    && h.contains("Chưa có tóm tắt AI")
            );
            assert!(!h.contains("<img"));
        }
        let index: serde_json::Value = serde_json::from_str(&p["search-index.json"]).unwrap();
        assert_eq!(index["rows"].as_array().unwrap().len(), 15);
        for row in index["rows"].as_array().unwrap() {
            let route = row["route"].as_str().unwrap();
            assert!(p.contains_key(&format!("{}index.html", route.trim_start_matches('/'))));
            assert_eq!(row["current_status"], "unknown");
        }
    }
    #[test]
    fn only_evidenced_audiences_show_each_document() {
        let docs = load_registry().unwrap();
        let p = pages().unwrap();
        for facet in Audience::ALL {
            let page = &p[&format!("catalog/{}/index.html", facet.slug())];
            for d in &docs {
                assert_eq!(
                    page.contains(&format!("href=\"{}\"", d.route)),
                    facet == Audience::All || d.audiences.contains(&facet)
                );
            }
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
        assert_eq!(x.len(), 27);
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
