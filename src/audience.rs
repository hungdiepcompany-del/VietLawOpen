//! One corpus, many evidence-based facets. No automatic audience implications.
use crate::{
    corpus::{CorpusDocument, CorpusError},
    document_view::esc,
};
use std::{collections::BTreeSet, fmt::Write};
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Audience {
    All,
    Family,
    Business,
    Employment,
    AccountingTax,
    LandConstruction,
    PublicAdministration,
}
impl Audience {
    pub const ALL: [Self; 7] = [
        Self::All,
        Self::Family,
        Self::Business,
        Self::Employment,
        Self::AccountingTax,
        Self::LandConstruction,
        Self::PublicAdministration,
    ];
    pub fn slug(self) -> &'static str {
        match self {
            Self::All => "tat-ca",
            Self::Family => "ca-nhan-gia-dinh",
            Self::Business => "ho-kinh-doanh-doanh-nghiep",
            Self::Employment => "lao-dong-nhan-su",
            Self::AccountingTax => "ke-toan-thue",
            Self::LandConstruction => "dat-dai-xay-dung",
            Self::PublicAdministration => "hanh-chinh-cong",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Tất cả văn bản",
            Self::Family => "Cá nhân & gia đình",
            Self::Business => "Hộ kinh doanh & doanh nghiệp",
            Self::Employment => "Người lao động & nhân sự",
            Self::AccountingTax => "Kế toán & thuế",
            Self::LandConstruction => "Đất đai & xây dựng",
            Self::PublicAdministration => "Hành chính & công",
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AudienceTag {
    pub audience: Audience,
    pub anchor: String,
    pub exact_quote: String,
    pub rationale: String,
}
pub struct CatalogEntry<'a> {
    doc: &'a CorpusDocument,
    tags: Vec<AudienceTag>,
}
impl<'a> CatalogEntry<'a> {
    /// Anchor and quote are checked, not semantic categorization. For synthetic tests only;
    /// official tags require an explicit evidence review before a release.
    pub fn synthetic(doc: &'a CorpusDocument, tags: Vec<AudienceTag>) -> Result<Self, CorpusError> {
        if doc.requires_source_review() {
            return Err(CorpusError("official category review pending"));
        }
        let mut seen = BTreeSet::new();
        for tag in &tags {
            if tag.audience == Audience::All
                || !seen.insert((tag.audience, &tag.anchor))
                || tag.rationale.trim().is_empty()
                || tag.rationale.len() > 1024
                || tag.exact_quote.trim().is_empty()
                || !doc
                    .section(&tag.anchor)
                    .is_some_and(|s| s.text.contains(&tag.exact_quote))
            {
                return Err(CorpusError("category evidence missing"));
            }
        }
        Ok(Self { doc, tags })
    }
    fn matches(&self, facet: Audience) -> bool {
        facet == Audience::All || self.tags.iter().any(|t| t.audience == facet)
    }
}
/// Produces a local static catalog page per facet, no public site writes, no invented counts.
/// The links describe the future generated static route layout; no deployed endpoints claimed.
pub fn render_synthetic_catalog(entries: &[CatalogEntry<'_>], facet: Audience) -> String {
    let mut h = String::from(
        "<!doctype html><html lang=\"vi\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>VietLawOpen · Danh mục mẫu</title><style>body{font:17px/1.6 system-ui,sans-serif;max-width:980px;margin:auto;padding:16px;background:#fafbf9;color:#132f39}nav ul{list-style:none;display:flex;flex-wrap:wrap;gap:8px;padding:0}a{display:block;color:#086553;padding:9px 12px;min-height:44px;box-sizing:border-box}a[aria-current=page]{font-weight:bold;text-decoration:underline;background:#e7f2ec}a:focus-visible{outline:3px solid #a44a0b}</style><nav aria-label=\"Nhóm đối tượng\"><ul>",
    );
    for group in Audience::ALL {
        let current = if group == facet {
            " aria-current=\"page\""
        } else {
            ""
        };
        write!(
            &mut h,
            "<li><a href=\"/catalog/{}/\"{}>{}</a></li>",
            group.slug(),
            current,
            esc(group.label())
        )
        .unwrap();
    }
    write!(
        &mut h,
        "</ul></nav><main><p>BẢN MẪU — chưa có dữ liệu luật được công bố</p><h1>{}</h1>",
        esc(facet.label())
    )
    .unwrap();
    let mut docs = BTreeSet::new();
    let mut list = String::new();
    for entry in entries.iter().filter(|e| e.matches(facet)) {
        let doc = entry.doc;
        let t = doc.text();
        if !docs.insert(&t.doc_key) {
            continue;
        }
        write!(
            &mut list,
            "<li><a href=\"/documents/{}/\">{}</a><p>{} · {} · Chưa xác minh</p></li>",
            esc(&t.doc_key.replace(':', "-")),
            esc(&t.title),
            esc(&t.number),
            esc(&t.issuer)
        )
        .unwrap();
    }
    if list.is_empty() {
        h.push_str("<p>Chưa có văn bản được duyệt cho nhóm này.</p>");
    } else {
        write!(&mut h, "<ul>{list}</ul>").unwrap();
    }
    h.push_str("</main></html>");
    h
}
