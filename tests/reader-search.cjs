"use strict";
// Generate file first: VIETLAW_SEARCH_VECTORS=/tmp/vietlaw-search-vectors.json cargo test search_view::tests
// Then: node tests/reader-search.cjs /tmp/vietlaw-search-vectors.json
const assert=require("node:assert/strict");
const fs=require("node:fs");
const {search}=require("../src/reader_search.js");
const vectors=JSON.parse(fs.readFileSync(process.argv[2],"utf8"));
for(const c of vectors.cases){
 const got=search(vectors.index,c.filters);
 assert.equal(got.guidance,c.guidance,JSON.stringify(c.filters));
 assert.deepEqual(got.hits.map(({doc_key,rank,anchor,snippet,current_status})=>({doc_key,rank,anchor,snippet,current_status})),c.hits,JSON.stringify(c.filters));
}
assert.throws(()=>search(vectors.index,{from:"2025-02-30"}));
assert.throws(()=>search(vectors.index,{q:"/"}));
assert.throws(()=>search(vectors.index,{q:"a ".repeat(13)}));
const attack=structuredClone(vectors.index);
attack.rows[0].route="javascript:alert(1)";
const safe=search(attack,{q:"cong bao dien tu"}).hits;
assert.ok(safe.every(h=>h.doc_key!==attack.rows[0].doc_key && !String(h.route).startsWith("javascript:")));
const js=fs.readFileSync(require.resolve("../src/reader_search.js"),"utf8");
assert.ok(js.includes("n.textContent=text"));
assert.ok(!/innerHTML|insertAdjacentHTML|eval\(/.test(js));
console.log(vectors.cases.length+" actual-document Rust/JS parity cases and 5 guards passed");
// Test-only fixture; never emitted in the reader.
{
 const terms=t=>({exact:[t],folded:[t]});
 const parts=["main","annex"].map((component,i)=>({component,source_pdf:"https://example.invalid/"+component+".pdf",pdf_sha256:String(i+1).repeat(64),page_count:2}));
 const section=(p,t)=>({anchor:t,text:t,terms:terms(t),source_component:p.component,source_pdf:p.source_pdf,pdf_sha256:p.pdf_sha256,physical_pages:[2]});
 const d={doc_key:"test-only",title:"fixture",title_terms:terms("fixture"),number:"1/SYN",issuer:"Example",issuer_folded:"example",issued_on:"2000-01-01",route:"/documents/fixture/",current_status:"unknown",source_components:parts,sections:[section(parts[0],"body"),section(parts[1],"appendix")]};
 for(const [q,c] of [["1/SYN","main"],["fixture","main"],["body","main"],["appendix","annex"]]){
   const h=search({rows:[d]},{q}).hits[0];assert.equal(h.source_component,c);assert.equal(h.pdf_sha256,parts.find(p=>p.component===c).pdf_sha256);assert.ok(h.href.startsWith(d.route));
 }
 const bad=structuredClone(d);bad.sections[1].physical_pages=[3];assert.throws(()=>search({rows:[bad]},{q:"appendix"}));
 bad.sections[1].physical_pages=[2];bad.sections[1].pdf_sha256=parts[0].pdf_sha256;assert.throws(()=>search({rows:[bad]},{q:"appendix"}));
 d.source_pdf=parts[0].source_pdf;assert.throws(()=>search({rows:[d]},{q:"fixture"}));
 console.log("Bundle title, number, body and annex PDF attribution and 3 rejection cases passed");
}
