use vietlawopen::{
    audience::{Audience, AudienceTag, CatalogEntry, render_synthetic_catalog},
    corpus::{CorpusDocument, DocumentText, OfficialSourceProof, Section},
    document_view::render_synthetic_document,
    summary::{SummaryBullet, SummaryDraft},
};
fn sample() -> DocumentText {
    DocumentText {
        doc_key: "demo:content01".into(),
        number: "01/TEST".into(),
        title: "Văn bản mẫu".into(),
        issuer: "Cơ quan giả lập".into(),
        issued_on: Some("2026-01-01".into()),
        stated_effective_on: None,
        sections: vec![Section {
            anchor: "d1-k1".into(),
            label: "Điều 1 khoản 1 mẫu".into(),
            text: "Mẫu: không tự kết luận hiệu lực. <script>không chạy</script>".into(),
        }],
    }
}
fn draft(doc: &CorpusDocument) -> SummaryDraft {
    SummaryDraft {
        document_version_sha256: doc.version_hash().into(),
        provider: "synthetic-test".into(),
        model: "fixture-not-ai".into(),
        provider_receipt_id: "demo-fixture".into(),
        prompt_sha256: "0".repeat(64),
        bullets: vec![SummaryBullet {
            text: "Mẫu tóm tắt".into(),
            anchor: "d1-k1".into(),
            exact_supporting_quote: "không tự kết luận hiệu lực".into(),
        }],
    }
}
#[test]
fn document_on_site_and_safe_links() {
    let doc = CorpusDocument::synthetic(sample()).unwrap();
    let draft = draft(&doc);
    let checked = draft.check(&doc).unwrap();
    let h = render_synthetic_document(&doc, Some(&checked)).unwrap();
    for t in [
        "Toàn văn mẫu",
        "href=\"#d1-k1\"",
        "id=\"d1-k1\"",
        "&lt;script&gt;",
        "chưa chạy AI thật",
        "Chưa xác minh",
    ] {
        assert!(h.contains(t));
    }
    assert!(!h.contains("<script>"));
    assert!(
        render_synthetic_document(&doc, None)
            .unwrap()
            .contains("Chưa có tóm tắt AI")
    );
}
#[test]
fn invalid_summary_and_version() {
    let doc = CorpusDocument::synthetic(sample()).unwrap();
    let mut bad = draft(&doc);
    bad.bullets[0].anchor = "missing".into();
    assert!(bad.check(&doc).is_err());
    let mut bad = draft(&doc);
    bad.bullets[0].exact_supporting_quote = "tự động có hiệu lực".into();
    assert!(bad.check(&doc).is_err());
    let mut updated = sample();
    updated.sections[0].text.push_str(" Mẫu bổ sung.");
    let next = CorpusDocument::synthetic(updated).unwrap();
    assert_ne!(next.version_hash(), doc.version_hash());
    assert!(draft(&doc).check(&next).is_err());
}
#[test]
fn source_candidate_not_publishable() {
    let mut text = sample();
    text.doc_key = "congbao:TEST-ONLY".into();
    let proof = OfficialSourceProof {
        portal_url: "https://congbao.chinhphu.vn/test-only".into(),
        signed_pdf_url: "https://datafiles.chinhphu.vn/test-only.pdf".into(),
        pdf_sha256: "a".repeat(64),
        attribution: "Giả lập thử cấu trúc".into(),
        reuse_basis_url: "https://datafiles.chinhphu.vn/test-only.pdf".into(),
        attribution_terms_url: "https://congbao.chinhphu.vn/test-only".into(),
        reviewed_on: "2026-12-30".into(),
        acquisition_method: "manual-individual-official-text".into(),
    };
    let candidate = CorpusDocument::official_intake(text.clone(), &proof).unwrap();
    assert_eq!(candidate.source_proof(), Some(&proof));
    assert!(render_synthetic_document(&candidate, None).is_err());
    let mut invalid = proof;
    invalid.portal_url = "https://congbao.chinhphu.vn.evil.invalid/fake".into();
    assert!(CorpusDocument::official_intake(text, &invalid).is_err());
}
#[test]
fn catalog_shared_corpus_evidence_and_empty() {
    let doc = CorpusDocument::synthetic(sample()).unwrap();
    let tag = AudienceTag {
        audience: Audience::Family,
        anchor: "d1-k1".into(),
        exact_quote: "không tự kết luận hiệu lực".into(),
        rationale: "Nhãn tổng hợp chỉ thử cơ chế".into(),
    };
    let entry = CatalogEntry::synthetic(&doc, vec![tag.clone()]).unwrap();
    let duplicate = CatalogEntry::synthetic(&doc, vec![tag.clone()]).unwrap();
    let entries = [entry, duplicate];
    let family = render_synthetic_catalog(&entries, Audience::Family);
    assert_eq!(
        family
            .matches("href=\"/documents/demo-content01/\"")
            .count(),
        1
    );
    for group in Audience::ALL {
        assert!(family.contains(group.slug()));
    }
    assert!(family.contains("aria-current=\"page\""));
    let empty = render_synthetic_catalog(&entries, Audience::AccountingTax);
    assert!(empty.contains("Chưa có văn bản được duyệt"));
    assert!(!empty.contains("Văn bản mẫu"));
    let mut bad = tag;
    bad.anchor = "missing".into();
    assert!(CatalogEntry::synthetic(&doc, vec![bad]).is_err());
}

#[test]
fn provincial_source_gate_is_exactly_one_reviewed_record() {
    let raw: serde_json::Value =
        serde_json::from_str(include_str!("../data/approved/kh-03-2026-nq-hdnd.json")).unwrap();
    let text: DocumentText = serde_json::from_value(raw["document"].clone()).unwrap();
    let proof: OfficialSourceProof = serde_json::from_value(raw["source_proof"].clone()).unwrap();
    assert!(CorpusDocument::official_intake(text.clone(), &proof).is_ok());
    let mut other = proof.clone();
    other.portal_url = other.portal_url.replace("23058", "23059");
    assert!(CorpusDocument::official_intake(text.clone(), &other).is_err());
    let mut other = proof.clone();
    other.pdf_sha256 = "0".repeat(64);
    assert!(CorpusDocument::official_intake(text.clone(), &other).is_err());
    let mut other = proof.clone();
    other.attribution = "Nguồn khác".into();
    assert!(CorpusDocument::official_intake(text.clone(), &other).is_err());
    let mut other_text = text.clone();
    other_text.doc_key = "chinhphu:23058".into();
    assert!(CorpusDocument::official_intake(other_text, &proof).is_err());
    let mut other_text = text;
    other_text.doc_key = "congbaokhanhhoa:23059".into();
    assert!(CorpusDocument::official_intake(other_text, &proof).is_err());
}

#[test]
fn central_portal_alias_is_exactly_one_reviewed_record() {
    let raw: serde_json::Value =
        serde_json::from_str(include_str!("../data/approved/tt-130-2017-tt-btc.json")).unwrap();
    let text: DocumentText = serde_json::from_value(raw["document"].clone()).unwrap();
    let proof: OfficialSourceProof = serde_json::from_value(raw["source_proof"].clone()).unwrap();
    assert!(CorpusDocument::official_intake(text.clone(), &proof).is_ok());
    let mut other = proof.clone();
    other.portal_url = other.portal_url.replace("193144", "193145");
    assert!(CorpusDocument::official_intake(text.clone(), &other).is_err());
    let mut other = proof.clone();
    other.pdf_sha256 = "0".repeat(64);
    assert!(CorpusDocument::official_intake(text.clone(), &other).is_err());
    let mut other = proof.clone();
    other.attribution = "Nguồn khác".into();
    assert!(CorpusDocument::official_intake(text.clone(), &other).is_err());
    let mut other_text = text;
    other_text.doc_key = "chinhphu:193145".into();
    assert!(CorpusDocument::official_intake(other_text, &proof).is_err());
}
