"use strict";
const test=require("node:test");
const assert=require("node:assert/strict");
const {createHash}=require("node:crypto");
const {loadIndex}=require("../src/reader_search.js");
const release="a".repeat(64),digest=b=>createHash("sha256").update(b).digest("hex");
const fixture=Buffer.from(JSON.stringify({schema_version:2,release_id:release,rows:[{doc_key:"demo-only",kind:"Luật"}]}));
test("exact bytes and release bound before search",async()=>{
 const v=await loadIndex(new Response(fixture),release,digest(fixture));assert.equal(v.release_id,release);
 await assert.rejects(loadIndex(new Response(fixture),"b".repeat(64),digest(fixture)),/schema/);
 await assert.rejects(loadIndex(new Response(Buffer.concat([fixture,Buffer.from(" ")])),release,digest(fixture)),/digest/);
 await assert.rejects(loadIndex(new Response(fixture),release,"bad"),/index/);
});
test("oversized streamed or declared content rejected and stream cancelled",async()=>{
 let cancelled=false;const big=new ReadableStream({pull(c){c.enqueue(new Uint8Array(4*1024*1024+1));},cancel(){cancelled=true;}});
 await assert.rejects(loadIndex(new Response(big),release,digest(fixture)),/size/);assert.equal(cancelled,true);
 await assert.rejects(loadIndex(new Response(fixture,{headers:{"content-length":"4294967296"}}),release,digest(fixture)),/size/);
});
test("invalid UTF-8, empty index and HTTP failure fail closed",async()=>{
 const invalid=Uint8Array.of(0xff);await assert.rejects(loadIndex(new Response(invalid),release,digest(invalid)));
 for(const payload of [{schema_version:1,release_id:release,rows:[{kind:"Luật"}]},{schema_version:2,release_id:release,rows:[{}]}]){
   const b=Buffer.from(JSON.stringify(payload));await assert.rejects(loadIndex(new Response(b),release,digest(b)),/schema/);
 }
 const empty=Buffer.from(JSON.stringify({schema_version:2,release_id:release,rows:[]}));await assert.rejects(loadIndex(new Response(empty),release,digest(empty)),/schema/);
 await assert.rejects(loadIndex(new Response(fixture,{status:503}),release,digest(fixture)),/index/);
});
