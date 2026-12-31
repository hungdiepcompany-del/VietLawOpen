// Source-only golden fixture validation, not a tax calculator or legal resolver.
const test=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const crypto=require('node:crypto');
const fixture=JSON.parse(fs.readFileSync(path.join(__dirname,'fixtures/vat/nq204-end-boundary.json'),'utf8'));
const raw=fs.readFileSync(path.join(__dirname,'../data/approved/nq-204-2025-qh15.json'));
const nq=JSON.parse(raw);
test('golden card is scoped to the exact existing approved document and anchors',()=>{
 const p=fixture.existing_document;
 assert.equal(fixture.fixture_only,true);
 assert.equal(fixture.audience,'accounting-tax');
 assert.equal(crypto.createHash('sha256').update(raw).digest('hex'),p.record_sha256);
 assert.equal(nq.document.doc_key,p.doc_key);assert.equal(nq.document.number,p.number);
 assert.equal(nq.document.issued_on,p.issued_on);
 assert.equal(nq.source_proof.pdf_sha256,p.pdf_sha256);
 assert.equal(nq.current_legal_status,p.current_legal_status);assert.equal(p.current_legal_status,'unknown');
 const d1=nq.document.sections.find(x=>x.anchor==='d1'),d2=nq.document.sections.find(x=>x.anchor===p.date_anchor);
 assert.ok(d1.text.includes('(còn 8%)')&&d1.text.includes('sản phẩm kim loại'));
 assert.ok(nq.source_locations.d1.clause_anchors.some(x=>x.scope_id===p.anchor_scope));
 assert.ok(d2.text.includes('31 tháng 12 năm 2026'));
 assert.ok(nq.audience_tags.some(x=>x.audience==='accounting-tax'&&x.anchor==='d1'));
 assert.equal(new Set(fixture.verified_sources.map(x=>x.id)).size,fixture.verified_sources.length);
 assert.ok(fixture.verified_sources.some(x=>x.id==='chinhphu:214310'&&x.kind==='normative'));
 assert.ok(fixture.verified_sources.some(x=>x.id==='114/VBHN-VPQH'&&x.kind==='official_consolidation'));
 assert.equal(fixture.verified_sources.filter(x=>x.kind==='official_guidance').length,2);
});
test('nominal interval ends at Vietnam midnight, not UTC midnight',()=>{
 const b=fixture.date_boundary,start=Date.parse(b.start_local),end=Date.parse(b.end_exclusive_local);
 assert.equal(b.timezone,'Asia/Ho_Chi_Minh');
 assert.equal(new Date(end).toISOString(),'2026-12-31T17:00:00.000Z');
 assert.equal(end,Date.parse(b.end_exclusive_utc));
 assert.equal(b.successor_coverage,'not_exhaustive_recheck_before_application');
 assert.equal(b.successor_found_in_bounded_official_review,false);
 for(const c of fixture.cases){
   const when=Date.parse(c.instant_utc);
   assert.equal(when>=start&&when<end,c.in_nominal_interval,c.id);
 }
});
test('golden examples distinguish eligible/excluded/unclassified and tax methods; no price advice',()=>{
 const cases=new Map(fixture.cases.map(c=>[c.id,c]));
 assert.equal(cases.size,8);
 const expectations=[
   ['eligible-before','applies',8],['eligible-exact','ends_conditional',10],['eligible-after','ends_conditional',10],
   ['metal-before','excluded',10],['metal-after','excluded',10],['unclassified-before','unknown',null],['unclassified-after','unknown',null],['direct-method','different_method',null]
 ];
 for(const [id,scope,rate] of expectations){assert.equal(cases.get(id).expected_scope,scope);assert.equal(cases.get(id).illustrative_rate_pct,rate);}
 const card=fixture.card.summary.join(' ')+fixture.card.caution;
 for(const phrase of ['đủ điều kiện','phương pháp khấu trừ','danh mục loại trừ','xác minh phân loại cụ thể','tỷ lệ doanh thu','Không tự đổi giá bán'])assert.ok(card.includes(phrase),phrase);
 assert.equal(fixture.scope,'temporary_nq204_reduction_only');
});
