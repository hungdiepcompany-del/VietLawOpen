//! Local renderer prototype; never called by the public dist generator.
use crate::{
    corpus::{CorpusDocument, CorpusError},
    summary::EvidenceCheckedDraft,
};
use std::fmt::Write;
pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace(char::from(39), "&#39;")
}
pub fn render_synthetic_document(
    doc: &CorpusDocument,
    draft: Option<&EvidenceCheckedDraft<'_>>,
) -> Result<String, CorpusError> {
    if doc.requires_source_review() {
        return Err(CorpusError(
            "official source review pending; public render disabled",
        ));
    }
    let d = doc.text();
    let mut html = String::from(
        "<!doctype html><html lang=\"vi\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>VietLawOpen mẫu</title><main><p>DỮ LIỆU GIẢ LẬP — không phải luật thật</p>",
    );
    write!(
        &mut html,
        "<h1>{}</h1><p>{} · {}</p><p>Hiệu lực: Chưa xác minh</p>",
        esc(&d.title),
        esc(&d.number),
        esc(&d.issuer)
    )
    .unwrap();
    if let Some(date) = &d.issued_on {
        write!(
            &mut html,
            "<p>Ngày ban hành ghi trong mẫu: {}</p>",
            esc(date)
        )
        .unwrap();
    }
    if let Some(date) = &d.stated_effective_on {
        write!(
            &mut html,
            "<p>Ngày áp dụng trong mẫu (không phải kết luận hiện hành): {}</p>",
            esc(date)
        )
        .unwrap();
    }
    if let Some(draft) = draft {
        let checked = draft.draft.check(doc)?;
        html.push_str("<section><h2>Mẫu tóm tắt chưa kiểm duyệt — chưa chạy AI thật</h2><ul>");
        for b in &checked.draft.bullets {
            write!(
                &mut html,
                "<li>{} <a href=\"#{}\">Căn cứ</a><blockquote>{}</blockquote></li>",
                esc(&b.text),
                esc(&b.anchor),
                esc(&b.exact_supporting_quote)
            )
            .unwrap();
        }
        html.push_str("</ul></section>");
    } else {
        html.push_str("<p>Chưa có tóm tắt AI được kiểm chứng.</p>");
    }
    html.push_str("<section><h2>Toàn văn mẫu</h2>");
    for s in &d.sections {
        write!(
            &mut html,
            "<article id=\"{}\"><h3>{}</h3><p style=\"white-space:pre-wrap\">{}</p></article>",
            esc(&s.anchor),
            esc(&s.label),
            esc(&s.text)
        )
        .unwrap();
    }
    write!(&mut html,"</section><p>Nguồn: <a href=\"{}\">{}</a></p><small>Mã phiên bản: {}</small></main></html>",esc(doc.source_url()),esc(doc.attribution()),doc.version_hash()).unwrap();
    Ok(html)
}
