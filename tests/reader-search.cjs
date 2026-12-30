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
