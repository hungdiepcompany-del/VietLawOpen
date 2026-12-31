//! Static, no-JavaScript publication view for the explicitly verified reader input.
use crate::{audience::Audience, document_view::esc, real_reader::VerifiedReaderDocument};
use std::{collections::BTreeSet, fmt::Write};

pub const STYLES: &str = r#"
:root{color-scheme:light;--ink:#132f39;--muted:#425a60;--link:#086553;--paper:#fafbf9;--line:#c9d7d2;--white:#fff;--wash:#eaf3ef;--focus:#a44a0b}
*{box-sizing:border-box}
body{margin:0;background:var(--paper);color:var(--ink);font:1rem/1.65 system-ui,-apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif}
a{color:var(--link);text-decoration:underline;text-underline-offset:.17em;overflow-wrap:anywhere}
a:hover{color:var(--ink)}
a:focus-visible,summary:focus-visible{outline:3px solid var(--focus);outline-offset:2px;border-radius:4px}
a:target,article:target{outline:2px solid var(--link);outline-offset:4px}
.skip{position:absolute;top:0;left:0;transform:translateY(-120%);padding:12px 20px;background:#fff;z-index:10}
.skip:focus{transform:translateY(0)}
.wrap{width:min(100%,1160px);margin-inline:auto;padding-inline:16px}
header{border-bottom:1px solid var(--line);background:#fff}
.brandbar{display:flex;align-items:center;flex-wrap:wrap;justify-content:space-between;gap:8px;padding-block:12px}
.brand{font-size:1.25rem;font-weight:750;text-decoration:none;letter-spacing:-.035em;display:inline-flex;align-items:center;min-height:44px}
.small,.eyebrow,.meta{color:var(--muted);font-size:.94rem}
.eyebrow{font-weight:650;letter-spacing:.025em}
header p{margin:0}
main{padding-block:24px 48px}
h1,h2,h3{line-height:1.3;overflow-wrap:anywhere}
h1{font-size:clamp(1.65rem,4vw,2.65rem);margin:.25em 0 .55em;letter-spacing:-.028em}
h2{font-size:clamp(1.25rem,2.6vw,1.65rem);margin:0 0 12px}
h3{font-size:1.17rem;margin:0 0 8px}
p{margin:0 0 12px}
ul,ol{padding-inline-start:1.35rem}
.nav-list,.facet-list,.actions{display:flex;flex-wrap:wrap;gap:8px;list-style:none;padding:0;margin:0}
.nav-list a,.facet-list a,.actions a,.source-page,.toc a{display:inline-flex;align-items:center;min-height:44px;padding:8px 12px;border-radius:6px}
.facet-list a,.actions a{background:#fff;border:1px solid var(--line);text-decoration:none}
.facet-list a[aria-current="page"]{background:var(--wash);border-color:var(--link);font-weight:700;text-decoration:underline}
.actions a.primary{background:var(--link);color:#fff;border-color:var(--link);font-weight:700}
.actions a.primary:hover{background:#064d40}
.panel,.card,.notice{border:1px solid var(--line);background:#fff;border-radius:10px;padding:16px;margin:16px 0}
.notice{background:#fff8e5;border-color:#d8bb75}
.notice strong{color:#604515}
.meta{display:flex;flex-wrap:wrap;gap:8px 20px;margin:8px 0 16px}
.badge{display:inline-block;background:#fff3cf;color:#65480a;font-weight:650;padding:4px 12px;border:1px solid #d4ba77;border-radius:6px}
.card h2 a{display:block;padding-block:5px;min-height:44px}
.read-grid{display:grid;grid-template-columns:minmax(0,1fr);gap:20px}
.reader{max-width:76ch;width:100%;min-width:0}
.reader article{border-top:1px solid var(--line);padding-block:24px}
.reader article:first-of-type{border-top:0}
.source-text{white-space:pre-wrap;overflow-wrap:anywhere;font:inherit;line-height:1.8;margin:12px 0 0;tab-size:2}
.source-page{padding-left:0;font-size:.94rem}
.toc{min-width:0}
.reader-jump,.reader-return{margin-block:12px}
.reader-return a{display:inline-flex;align-items:center;min-height:44px;font-size:.94rem}
#reader-toc,#fulltext,.reader article{scroll-margin-top:12px}
#reader-toc:target summary{outline:2px solid var(--link);outline-offset:3px}
.toc h3{font-size:1rem;margin:16px 0 8px}
.toc summary{cursor:pointer;min-height:44px;display:list-item; padding-block:10px;font-weight:700}
.toc ol{margin:8px 0}
.toc li+li{border-top:1px solid var(--line)}
.toc a{width:100%;padding-inline:4px}
dl{margin:0;display:grid;grid-template-columns:1fr}
dt{font-weight:700;color:var(--muted);margin-top:8px}
dd{margin:0}
details{min-width:0}
#doc-search-controls{display:grid;gap:12px;padding:0;border:0;min-width:0;margin:0}
.search-main,.search-filters,.search-field{display:grid;gap:8px;min-width:0}
.search-field label{font-weight:650}
.search-options summary{cursor:pointer;min-height:44px;padding-block:10px;font-weight:650;color:var(--link)}
.search-options[open]{border-top:1px solid var(--line);padding-top:8px}
.search-options[open] .search-filters{padding-block:4px 8px}
.catalog-note{max-width:76ch}
#doc-search-controls input,#doc-search-controls select,#doc-search-controls button,#doc-search-more{font:inherit;min-height:44px;min-width:0;border:1px solid var(--line);border-radius:6px;padding:8px 12px;color:var(--ink);background:#fff}
#doc-search-controls button,#doc-search-more{background:var(--link);border-color:var(--link);color:#fff;font-weight:700;cursor:pointer}
#doc-search-controls:disabled{opacity:.6}
#doc-search-controls input:focus-visible,#doc-search-controls select:focus-visible,#doc-search-controls button:focus-visible,#doc-search-more:focus-visible{outline:3px solid var(--focus);outline-offset:2px}
#doc-search-results li{border-top:1px solid var(--line);padding-block:12px}
@media(min-width:768px){.search-main{grid-template-columns:minmax(0,1fr) auto;align-items:end;gap:12px}.search-filters{grid-template-columns:repeat(2,minmax(0,1fr));gap:12px}}
code{overflow-wrap:anywhere;word-break:break-all;font:inherit}
footer{border-top:1px solid var(--line);padding-block:20px;background:#fff;font-size:.95rem}
footer p{margin-bottom:8px}
@media(min-width:768px){.wrap{padding-inline:24px}.panel,.card,.notice{padding:24px}dl{grid-template-columns:max-content minmax(0,1fr);column-gap:20px}dd{margin-top:8px}}
@media(min-width:1024px){.read-grid{grid-template-columns:minmax(0,1fr) minmax(240px,300px);gap:32px}.toc{grid-column:2;grid-row:1}.reader{grid-column:1;grid-row:1}}
.catalog{font-size:.95rem}
.catalog .eyebrow{font-size:.74rem;text-transform:uppercase;letter-spacing:.12em;margin:0;color:var(--link)}
.catalog h1{font-size:clamp(1.65rem,3vw,2.3rem);margin:0 0 .35em}
.catalog .facet-list{display:flex;gap:4px;flex-wrap:nowrap;overflow-x:auto;padding:2px 2px 5px}
.catalog .facet-list li{flex:none}
.catalog .facet-list a{padding:6px 9px;font-size:.82rem}
.catalog .panel{padding:10px 14px;margin:6px 0 12px}
.catalog #doc-search-heading,.catalog .search-field:has(#doc-search-q) label{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)}
.catalog #doc-search-help,.catalog #doc-search-status{font-size:.84rem;color:var(--muted);margin:0 0 4px}
.catalog #doc-search-status:empty,.catalog #doc-search-results:empty{display:none}
.catalog .search-main{grid-template-columns:minmax(0,1fr) auto;align-items:end}
.catalog #doc-search-controls{gap:0}
.catalog .search-options summary{font-size:.88rem}
.catalog .group-title{font-size:1.08rem;margin:0 0 2px}
.catalog .catalog-count{color:var(--muted);font-size:.85rem;margin:0 0 8px}
.catalog-table{width:100%;border-spacing:0;border:1px solid var(--line);border-radius:8px;background:#fff;overflow:hidden;font-variant-numeric:tabular-nums}
.catalog-table th,.catalog-table td{text-align:left;vertical-align:top;padding:9px 10px;border-top:1px solid var(--line)}
.catalog-table thead th{border:0;background:var(--wash);color:var(--ink);font-size:.75rem;letter-spacing:.015em}
.catalog-table tbody tr:hover,.catalog-table tbody tr:focus-within{background:#f6faf8}
.catalog-table tbody th{width:44%;font-weight:400}
.catalog-table td{font-size:.85rem}
.catalog-table .record{display:block;min-height:44px;text-decoration:none;line-height:1.4}
.catalog-table .record:hover .title,.catalog-table .record:focus-visible .title{text-decoration:underline}
.catalog-table .ref{display:block;font-size:.76rem;font-weight:700}
.catalog-table .title{display:block;font-weight:650;color:var(--ink)}
.catalog-table .issuer{display:block;color:var(--muted);font-size:.78rem}
.catalog-table .date{white-space:nowrap}
.catalog-table .status{color:#73500b}
@media(min-width:1000px){.catalog .facet-list{flex-wrap:wrap}}
@media(max-width:767px){
.catalog-table,.catalog-table tbody{display:block}
.catalog-table thead{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)}
.catalog-table tbody tr{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:4px 8px;padding:10px 12px}
.catalog-table tbody tr+tr{border-top:1px solid var(--line)}
.catalog-table tbody th,.catalog-table tbody td{border:0;width:auto;padding:0}
.catalog-table tbody th,.catalog-table .aud,.catalog-table .status{grid-column:1/-1}
.catalog-table td{line-height:1.4}
.catalog-table td::before{content:attr(data-label) ": ";font-weight:600;color:var(--muted);font-size:.78rem}
.catalog-table .date{white-space:normal}
}

@media print{header,.toc,.skip,.actions,.reader-jump,.reader-return,footer .nav-list{display:none}body{background:#fff;color:#000}.wrap{width:100%;padding:0}.read-grid{display:block}.reader{max-width:none}.notice{border:1px solid #999}a{color:#000}}
"#;

// Exact CSS bytes, independently verified on every static build. Shared asset
// avoids repeating the full stylesheet in each legal text/catalog HTML.
pub const STYLE_SHA256: &str = "5d0b5e132facdf59461e5addbbab0c177c9949c7fe7f81ba7cd87215883f409f";
pub const STYLE_PATH: &str =
    "reader-style-5d0b5e132facdf59461e5addbbab0c177c9949c7fe7f81ba7cd87215883f409f.css";
const STYLE_SRI: &str = "sha256-XQteEy+s31lGHlrdu6sMF3yZScf+f4G6fNhyFYg/QJ8=";

fn begin(title: &str) -> String {
    format!(
        "<!doctype html><html lang=\"vi\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{} · VietLawOpen</title><link rel=\"stylesheet\" href=\"/{STYLE_PATH}\" integrity=\"{STYLE_SRI}\" crossorigin=\"anonymous\"></head><body><a class=\"skip\" href=\"#main\">Chuyển đến nội dung</a><header><div class=\"wrap brandbar\"><a class=\"brand\" href=\"/\">VietLawOpen</a><nav aria-label=\"Điều hướng chính\"><ul class=\"nav-list\"><li><a href=\"/catalog/tat-ca/\">Danh mục văn bản</a></li><li><a href=\"/\">Trang chủ</a></li></ul></nav></div></header><main class=\"wrap\" id=\"main\" tabindex=\"-1\">",
        esc(title)
    )
}

fn end(h: &mut String, doc: Option<&VerifiedReaderDocument>) {
    h.push_str("</main><footer><div class=\"wrap\"><p><strong>VietLawOpen</strong> · Công cụ tra cứu độc lập, không phải trang thông tin của cơ quan nhà nước, không cung cấp tư vấn pháp lý.</p>");
    if let Some(doc) = doc {
        write!(h, "<p>{}</p><p>Đối chiếu <a href=\"{}\">hồ sơ văn bản chính thức</a> trước khi sử dụng.</p>",
            esc(doc.document.attribution()), esc(doc.document.source_url())).unwrap();
    } else {
        h.push_str("<p>Thông tin nguồn và liên kết đối chiếu được ghi tại từng văn bản.</p>");
    }
    h.push_str("<ul class=\"nav-list\"><li><a href=\"/\">Trang chủ</a></li><li><a href=\"/catalog/tat-ca/\">Danh mục</a></li></ul></div></footer></body></html>");
}

fn belongs(doc: &VerifiedReaderDocument, facet: Audience) -> bool {
    facet == Audience::All || doc.audiences.contains(&facet)
}

fn facets(h: &mut String, docs: &[&VerifiedReaderDocument], facet: Audience) {
    h.push_str("<nav aria-label=\"Nhóm đối tượng\"><ul class=\"facet-list\">");
    for group in Audience::ALL {
        let current = if group == facet {
            " aria-current=\"page\""
        } else {
            ""
        };
        write!(
            h,
            "<li><a href=\"/catalog/{}/\"{}>{} ({})</a></li>",
            group.slug(),
            current,
            esc(group.label()),
            docs.iter().filter(|doc| belongs(doc, group)).count()
        )
        .unwrap();
    }
    h.push_str("</ul></nav>");
}

fn component_label(component: crate::source_bundle::Component) -> &'static str {
    use crate::source_bundle::Component::{Annex, Main};
    match component {
        Main => "Văn bản chính",
        Annex => "Phụ lục",
    }
}
fn source_link(h: &mut String, doc: &VerifiedReaderDocument, anchor: &str, label: &str) {
    if let Some(bundle) = doc.document.source_bundle() {
        if let Some(a) = bundle.anchors.iter().find(|a| a.anchor == anchor)
            && let Some((pdf, _, pages)) = doc.component_pages(anchor)
            && let Some(page) = pages.first()
        {
            let url = format!("{pdf}#page={page}");
            let numbers = pages
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            write!(
                h,
                "<a class=\"source-page\" href=\"{}\">Đối chiếu PDF · {} · Trang {}</a>",
                esc(&url),
                component_label(a.component),
                esc(&numbers)
            )
            .unwrap();
        }
        return;
    }
    let Some(proof) = doc.document.source_proof() else {
        return;
    };
    // Source location is a reviewed label (e.g. "1, 2" or "PDF trang 13").
    // Extract only the first physical page in the reviewed PDF; never
    // construct a fragment from an unvalidated label or arbitrary URL.
    let first = label
        .split(|c: char| !c.is_ascii_digit())
        .find(|s| !s.is_empty())
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&page| (1..=doc.page_count).contains(&page));
    let url = if let Some(page) = first {
        format!("{}#page={page}", proof.signed_pdf_url)
    } else {
        proof.signed_pdf_url.clone()
    };
    write!(
        h,
        "<a class=\"source-page\" href=\"{}\">Đối chiếu PDF · {}</a>",
        esc(&url),
        esc(label)
    )
    .unwrap();
}

pub fn render_catalog(
    docs: &[VerifiedReaderDocument],
    facet: Audience,
    release_id: &str,
    index_sha: &str,
    metadata_sha: &str,
) -> Result<String, crate::corpus::CorpusError> {
    render_catalog_with_review(docs, facet, release_id, index_sha, metadata_sha, None)
}
pub(crate) fn render_catalog_with_review(
    docs: &[VerifiedReaderDocument],
    facet: Audience,
    release_id: &str,
    index_sha: &str,
    metadata_sha: &str,
    review: Option<&crate::reviewed_summary::ReviewedSectionSummary>,
) -> Result<String, crate::corpus::CorpusError> {
    let mut h = begin(facet.label());
    let mut seen = BTreeSet::new();
    let unique: Vec<_> = docs
        .iter()
        .filter(|doc| seen.insert(doc.document.text().doc_key.as_str()))
        .collect();
    h.push_str(r#"<div class="catalog"><p class="eyebrow">Thư viện pháp luật Việt Nam</p><h1>Tra cứu văn bản</h1>"#);
    facets(&mut h, &unique, facet);
    h.push_str(&crate::search_view::render_search(
        release_id,
        index_sha,
        metadata_sha,
        unique.len(),
    ));
    let selected: Vec<_> = unique
        .into_iter()
        .filter(|doc| belongs(doc, facet))
        .collect();
    write!(h, r#"<h2 class="group-title">{}</h2><p class="catalog-count">{} văn bản trong danh mục · Không đại diện toàn bộ hệ thống pháp luật.</p>"#, esc(facet.label()), selected.len()).unwrap();
    if selected.is_empty() {
        h.push_str(r#"<p>Chưa có văn bản cho nhóm này. <a href="/catalog/tat-ca/">Xem tất cả văn bản</a>.</p>"#);
    } else {
        h.push_str(r#"<table class="catalog-table" aria-label="Danh mục văn bản"><thead><tr><th scope="col">Văn bản / Cơ quan</th><th scope="col">Nhóm đối tượng</th><th scope="col">Ngày ban hành</th><th scope="col">Hiệu lực ghi trên văn bản</th><th scope="col">Hiệu lực hiện tại</th></tr></thead><tbody>"#);
        for doc in selected {
            let d = doc.document.text();
            let groups = doc
                .audiences
                .iter()
                .map(|a| esc(a.label()))
                .collect::<Vec<_>>()
                .join(" · ");
            let effective =
                d.stated_effective_on
                    .as_deref()
                    .unwrap_or(if d.doc_key == "chinhphu:215244" {
                        "Không có ngày riêng"
                    } else {
                        "Chưa xác minh"
                    });
            write!(h, r#"<tr><th scope="row"><a class="record" href="{}"><span class="ref">{} · {}</span><span class="title">{}</span></a><span class="issuer">{}</span></th><td class="aud" data-label="Đối tượng">{}</td><td class="date" data-label="Ban hành">{}</td><td class="date" data-label="Hiệu lực ghi nhận">{}</td><td class="status" data-label="Hiệu lực hiện tại">Chưa xác minh</td></tr>"#,
                esc(&doc.route), esc(&doc.kind), esc(&d.number), esc(&d.title), esc(&d.issuer), if groups.is_empty() {"Chưa phân nhóm"} else {&groups},
                esc(d.issued_on.as_deref().unwrap_or("Chưa xác minh")), esc(effective)).unwrap();
        }
        h.push_str("</tbody></table>");
    }
    if docs
        .iter()
        .any(|doc| review.is_some_and(|r| r.matches_document(&doc.document)) && belongs(doc, facet))
    {
        h.push_str("<p class=\"small\">Điều 1 Nghị quyết 110 có tóm tắt AI đã đối chiếu trong trang văn bản.</p>");
    }
    h.push_str("</div>");
    end(&mut h, None);
    Ok(h)
}

fn render_audience_evidence(h: &mut String, doc: &VerifiedReaderDocument) {
    if doc.audience_evidence.is_empty() {
        return;
    }
    h.push_str("<details class=\"panel\"><summary>Căn cứ phân nhóm</summary><p>Căn cứ tra cứu trong bản văn đã đối chiếu; không phải kết luận về hiệu lực hiện tại hoặc trường hợp cụ thể.</p><ul>");
    for tag in &doc.audience_evidence {
        write!(h,r##"<li class="audience-evidence"><strong>{}</strong><p>{}</p><blockquote>{}</blockquote><p><a href="#{}">Đọc đoạn văn bản dẫn chứng</a></p></li>"##,esc(tag.audience.label()),esc(&tag.rationale),esc(&tag.exact_quote),esc(&tag.anchor)).unwrap();
    }
    h.push_str("</ul></details>");
}

pub fn render_document(doc: &VerifiedReaderDocument) -> Result<String, crate::corpus::CorpusError> {
    render_document_with_review(doc, None)
}
/// Accept only an opaque section review from the offline release controller.
pub fn render_document_with_review(
    doc: &VerifiedReaderDocument,
    review: Option<&crate::reviewed_summary::ReviewedSectionSummary>,
) -> Result<String, crate::corpus::CorpusError> {
    let d = doc.document.text();
    let mut h = begin(&d.title);
    h.push_str("<nav aria-label=\"Đường dẫn\" class=\"small\"><a href=\"/catalog/tat-ca/\">Danh mục</a></nav>");
    if !doc.audiences.is_empty() {
        h.push_str("<nav aria-label=\"Nhóm đối tượng của văn bản\"><ul class=\"facet-list\">");
        for audience in &doc.audiences {
            write!(
                &mut h,
                "<li><a href=\"/catalog/{}/\">{}</a></li>",
                audience.slug(),
                esc(audience.label())
            )
            .unwrap();
        }
        h.push_str("</ul></nav>");
    }
    write!(
        &mut h,
        "<p class=\"eyebrow\">{} · {}</p><h1>{}</h1><p><span class=\"badge\">Hiệu lực hiện tại: Chưa xác minh</span></p><dl class=\"panel\"><dt>Cơ quan ban hành</dt><dd>{}</dd><dt>Số, ký hiệu</dt><dd>{}</dd><dt>Ngày ban hành</dt><dd>{}</dd><dt>Ngày hiệu lực được ghi nhận từ bản gốc</dt><dd>{} (không phải kết luận còn hiệu lực hiện nay)</dd></dl>",
        esc(&doc.kind),
        esc(&d.number),
        esc(&d.title),
        esc(&d.issuer),
        esc(&d.number),
        esc(d.issued_on.as_deref().unwrap_or("Chưa xác minh")),
        esc(d.stated_effective_on.as_deref().unwrap_or(if d.doc_key == "chinhphu:215244" { "Không có ngày hiệu lực riêng của bản hợp nhất" } else { "Chưa xác minh" }))
    )
    .unwrap();
    render_audience_evidence(&mut h, doc);
    if d.doc_key == "chinhphu:175351" {
        h.push_str("<section class=\"notice\" aria-labelledby=\"original-law-version\"><h2 id=\"original-law-version\">Bản gốc lịch sử năm 2014</h2><p>Không phải văn bản hợp nhất hoặc xác nhận hiệu lực hiện hành. Đã có <a href=\"https://vanban.chinhphu.vn/?classid=1&amp;docid=214577&amp;orggroupid=1&amp;pageid=27160\">hồ sơ Luật 81/2025/QH15</a> và <a href=\"https://congbao.chinhphu.vn/van-ban/van-ban-hop-nhat-so-121-vbhn-vpqh-46059.htm\">hồ sơ văn bản hợp nhất 121/VBHN-VPQH ngày 27/08/2025</a> riêng. Không dùng quy định cũ ở Điều 123 như quy định hiện hành. Đọc <a href=\"/documents/vbhn-121-2025-vpqh/\">toàn văn hợp nhất tại VietLawOpen</a>; Luật 81 chỉ được dẫn chứng phần sửa đổi liên quan.</p><p>Hai phần chữ bị cắt một phần tại khoản 1 Điều 5 (PDF trang 4), khoản 2 Điều 34 (trang 12) được đối chiếu với <a href=\"https://congbao.chinhphu.vn/van-ban/luat-so-52-2014-qh13-6127.htm\">Công báo chính thức số 681 + 682, ngày 16/07/2014</a>, bản PDF được lập chỉ mục; chưa xác minh byte PDF Công báo, không phải bản sao ảnh nguyên dạng.</p></section>");
    }
    if matches!(d.doc_key.as_str(), "chinhphu:175351" | "chinhphu:215244") {
        h.push_str("<section class=\"notice\" aria-labelledby=\"family-consolidation\"><h2 id=\"family-consolidation\">Bản gốc, hợp nhất và mốc sửa đổi</h2><p><a href=\"/documents/luat-52-2014-qh13/#d123\">Điều 123 bản gốc 2014</a> · <a href=\"/documents/vbhn-121-2025-vpqh/#d123\">Điều 123 bản hợp nhất 27/08/2025</a> · <a href=\"/documents/vbhn-121-2025-vpqh/#note2\">Chú thích 2 trong bản hợp nhất</a>.</p><p><strong>Sửa đúng khoản 3 Điều 123:</strong> khoản 13 Điều 2 Luật 81/2025/QH15 thay cụm từ “Tòa án nhân dân cấp huyện” bằng “Tòa án nhân dân khu vực”. Điều 3 ghi 01/07/2025. <a href=\"https://datafiles.chinhphu.vn/cpp/files/vbpq/2025/7/81qh.signed.pdf#page=25\">PDF Luật 81, trang 25</a> · <a href=\"https://vanban.chinhphu.vn/?classid=1&amp;docid=214577&amp;orggroupid=1&amp;pageid=27160\">Hồ sơ nguồn</a>.</p><p>Văn bản hợp nhất xác thực ngày 27/08/2025, không có ngày hiệu lực riêng; không kết luận hiệu lực hiện tại hoặc thẩm quyền cho vụ việc cụ thể. Chưa rà soát đầy đủ điều khoản chuyển tiếp và thay đổi sau đó.</p></section>");
    }
    h.push_str(&crate::source_status_events::render_notice(doc, false)?);
    h.push_str(&crate::hue_source_relations::render_notice(doc, false)?);
    h.push_str("<nav class=\"reader-jump\" aria-label=\"Đi nhanh trong văn bản\"><ul class=\"actions\"><li><a href=\"#reader-toc\">Mục lục</a></li><li><a href=\"#fulltext\">Đọc nội dung</a></li>");
    if let Some(bundle) = doc.document.source_bundle()
        && let Some(first_annex) = bundle
            .anchors
            .iter()
            .find(|a| a.component == crate::source_bundle::Component::Annex)
    {
        write!(
            h,
            "<li><a href=\"#{}\">Đọc phụ lục</a></li>",
            esc(&first_annex.anchor)
        )
        .unwrap();
    }
    h.push_str("</ul></nav>");
    h.push_str("<section class=\"notice\" aria-labelledby=\"source-notice\"><h2 id=\"source-notice\">Thông tin đối chiếu nguồn</h2>");
    write!(
        &mut h,
        "<p>{}</p><p><strong>Lưu ý:</strong> Bản chữ chuẩn hóa, không phải bản sao nguyên dạng. Có thể có khác biệt về dấu, ký tự bị dấu đóng che, dấu chấm điền mẫu, xuống dòng hoặc bố cục.</p><ul>",
        esc(&doc.coverage_note)
    )
    .unwrap();
    for caveat in &doc.caveats {
        write!(&mut h, "<li>{}</li>", esc(caveat)).unwrap();
    }
    write!(
        &mut h,
        "</ul><p>{}</p><p>{}</p><ul class=\"actions\">",
        esc(&doc.metadata_conflict),
        esc(&doc.signature_note)
    )
    .unwrap();
    if let Some(proof) = doc.document.source_proof() {
        write!(
            &mut h,
            "<li><a class=\"primary\" href=\"{}\">Mở bản PDF nguồn chính thức</a></li>",
            esc(&proof.signed_pdf_url)
        )
        .unwrap();
    } else if let Some(bundle) = doc.document.source_bundle() {
        for c in &bundle.components {
            write!(
                h,
                "<li><a class=\"primary\" href=\"{}\">Mở PDF · {} ({} trang)</a></li>",
                esc(&c.exact_url),
                component_label(c.component),
                c.page_count
            )
            .unwrap();
        }
    }
    write!(
        &mut h,
        "<li><a href=\"{}\">Xem hồ sơ văn bản</a></li></ul></section><section class=\"panel\" aria-labelledby=\"summary\"><h2 id=\"summary\">Tóm tắt AI</h2>",
        esc(doc.document.source_url())
    )
    .unwrap();

    if let Some(r) = review.filter(|r| r.matches_document(&doc.document)) {
        write!(&mut h,r##"<p>Tóm tắt AI đã đối chiếu riêng <a href="#{}">Điều 1</a> của bản văn lịch sử này, không phải toàn văn. Hiệu lực hiện tại: Chưa xác minh.</p><ul>"##,esc(r.anchor())).unwrap();
        for bullet in r.bullets() {
            write!(&mut h,r##"<li><p>{}</p><blockquote>{}</blockquote><a href="#{}">Đọc trích dẫn trong Điều 1</a></li>"##,esc(&bullet.text),esc(&bullet.exact_supporting_quote),esc(r.anchor())).unwrap();
        }
        write!(&mut h,"</ul><p>Ngày đối chiếu: {} · Mô hình: {}</p><details><summary>Nguồn đối chiếu</summary><p>SHA-256 phiếu kết quả: <code>{}</code></p><p>SHA-256 bản đối chiếu: <code>{}</code></p></details>",esc(r.reviewed_on()),esc(r.model()),esc(r.receipt_sha256()),esc(r.review_sha256())).unwrap();
    } else {
        h.push_str("<p>Chưa có tóm tắt AI được kiểm chứng. Vui lòng đọc nội dung văn bản và mở PDF gốc để đối chiếu.</p>");
    }
    h.push_str("</section>");
    h.push_str(&crate::legal_relations::render_reviewed_relations(doc)?);
    h.push_str(&crate::additive_relations::render_additive_relations(doc)?);
    h.push_str(&crate::bundle_relations::render_bundle_relations(doc)?);
    h.push_str("<div class=\"read-grid\"><aside class=\"toc\" aria-label=\"Mục lục\"><details class=\"panel\" id=\"reader-toc\"><summary>Mục lục văn bản</summary><nav aria-label=\"Liên kết đến từng phần\">");
    if let Some(bundle) = doc.document.source_bundle() {
        for component in &bundle.components {
            write!(h, "<h3>{}</h3><ol>", component_label(component.component)).unwrap();
            for anchor in bundle
                .anchors
                .iter()
                .filter(|a| a.component == component.component)
            {
                let section = doc
                    .document
                    .section(&anchor.anchor)
                    .ok_or(crate::corpus::CorpusError("missing bundle section"))?;
                write!(
                    h,
                    "<li><a href=\"#{}\">{}</a></li>",
                    esc(&section.anchor),
                    esc(&section.label)
                )
                .unwrap();
            }
            h.push_str("</ol>");
        }
    } else {
        h.push_str("<ol>");
        for section in &d.sections {
            write!(
                h,
                "<li><a href=\"#{}\">{}</a></li>",
                esc(&section.anchor),
                esc(&section.label)
            )
            .unwrap();
        }
        h.push_str("</ol>");
    }
    h.push_str("</nav></details></aside><section class=\"reader\" aria-labelledby=\"fulltext\"><h2 id=\"fulltext\">Nội dung văn bản</h2>");
    for section in &d.sections {
        write!(
            &mut h,
            "<article id=\"{}\"><h3>{}</h3>",
            esc(&section.anchor),
            esc(&section.label)
        )
        .unwrap();
        if let Some(label) = doc.location.get(&section.anchor) {
            source_link(&mut h, doc, &section.anchor, label);
        }
        write!(
            &mut h,
            "<p class=\"source-text\">{}</p><p class=\"reader-return\"><a href=\"#reader-toc\">Về mục lục</a></p></article>",
            esc(&section.text)
        )
        .unwrap();
    }
    h.push_str("</section></div><section class=\"panel\" aria-labelledby=\"provenance\"><h2 id=\"provenance\">Xuất xứ và phiên bản</h2>");
    if let Some(proof) = doc.document.source_proof() {
        write!(
            &mut h,
            "<dl><dt>Ngày đối chiếu</dt><dd>{}</dd><dt>SHA-256 PDF gốc</dt><dd><code>{}</code></dd><dt>Mã phiên bản bản chữ</dt><dd><code>{}</code></dd></dl>",
            esc(&proof.reviewed_on),
            esc(&proof.pdf_sha256),
            esc(doc.document.version_hash())
        )
        .unwrap();
    } else if let Some(bundle) = doc.document.source_bundle() {
        h.push_str("<p>Hai tệp nguồn độc lập; mỗi mục dẫn đúng tệp và số trang vật lý. Không có PDF gộp.</p><dl>");
        for c in &bundle.components {
            write!(
                h,
                "<dt>SHA-256 PDF · {}</dt><dd><code>{}</code> ({} trang)</dd>",
                component_label(c.component),
                esc(&c.pdf_sha256),
                c.page_count
            )
            .unwrap();
        }
        write!(
            h,
            "<dt>Mã phiên bản bản chữ</dt><dd><code>{}</code></dd></dl>",
            esc(doc.document.version_hash())
        )
        .unwrap();
    }
    h.push_str("</section>");
    end(&mut h, Some(doc));
    Ok(h)
}

#[cfg(test)]
mod audience_evidence_tests {
    use super::*;
    #[test]
    fn approved_audience_evidence_only_in_its_own_reader() {
        let mut docs = crate::real_reader::load_registry().unwrap();
        assert_eq!(docs.len(), 15);
        let pages = crate::real_reader::pages().unwrap();
        let mut count = 0;
        let mut facets = std::collections::BTreeSet::new();
        for doc in &docs {
            let html = &pages[&format!("{}index.html", doc.route.trim_start_matches('/'))];
            let actual = html.matches("class=\"audience-evidence\"").count();
            assert_eq!(actual, doc.audience_evidence.len());
            count += actual;
            for tag in &doc.audience_evidence {
                facets.insert(tag.audience);
                assert!(doc.audiences.contains(&tag.audience));
                assert!(
                    doc.document
                        .section(&tag.anchor)
                        .unwrap()
                        .text
                        .contains(&tag.exact_quote)
                );
                assert!(html.contains(&format!("id=\"{}\"", esc(&tag.anchor))));
                assert!(html.contains(&format!(
                    r##"<a href="#{}">Đọc đoạn văn bản dẫn chứng</a>"##,
                    esc(&tag.anchor)
                )));
                assert!(html.contains(&format!(
                    "<blockquote>{}</blockquote>",
                    esc(&tag.exact_quote)
                )));
                assert!(html.contains(&format!("<p>{}</p>", esc(&tag.rationale))));
            }
        }
        assert_eq!(count, 27);
        assert_eq!(facets.len(), 6);
        for (name, html) in &pages {
            if !name.starts_with("documents/") {
                assert!(!html.contains("class=\"audience-evidence\""));
            }
        }
        // In-memory only escaping check (never published).
        let doc = &mut docs[0];
        doc.audience_evidence[0].rationale = "<em>synthetic</em>".into();
        let mut h = String::new();
        render_audience_evidence(&mut h, doc);
        assert!(h.contains("&lt;em&gt;synthetic&lt;/em&gt;"));
        assert!(!h.contains("<em>synthetic</em>"));
    }
}
