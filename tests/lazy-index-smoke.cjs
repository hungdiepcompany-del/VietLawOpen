"use strict";
// node tests/lazy-index-smoke.cjs <static-build> <chrome-executable>
const fs=require("node:fs"),path=require("node:path"),http=require("node:http"),assert=require("node:assert/strict"),{spawn}=require("node:child_process");
const root=path.resolve(process.argv[2]),chrome=process.argv[3];
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
async function until(check){for(let i=0;i<100;i++){const v=await check();if(v)return v;await sleep(50);}throw Error("timed out");}
let indexRequests=0, metadataRequests=0, corrupt=false, corruptMetadata=false;
const full=JSON.parse(fs.readFileSync(path.join(root,"search-index.json"),"utf8"));
const meta=JSON.parse(fs.readFileSync(path.join(root,"search-metadata.json"),"utf8"));
const {search}=require("../src/reader_search.js");
assert.equal(meta.rows.length,15);assert.equal(meta.index_kind,"metadata");
assert.ok(fs.statSync(path.join(root,"search-metadata.json")).size<=128*1024);
assert.deepEqual(meta.rows,full.rows.map(({sections,title_terms,...rest})=>rest));
const cases=full.rows.flatMap(d=>[{q:d.number},{q:" "+d.number.replaceAll("/"," / ")+" ",kind:d.kind,issuer:d.issuer},{kind:d.kind,issuer:d.issuer,from:d.issued_on||""},{kind:d.kind,through:"2025-12-31"}]);
for(const filters of cases)assert.deepEqual(search(meta,filters),search(full,filters));
assert.throws(()=>search(meta,{q:"moi nguoi phu thuoc"}));
const server=http.createServer((req,res)=>{
 const pathname=new URL(req.url,"http://localhost").pathname;
 const file=path.resolve(root,"."+pathname+(pathname.endsWith("/")?"index.html":""));
 if(!file.startsWith(root+path.sep)){res.writeHead(404).end();return;}
 if(!fs.existsSync(file)||!fs.statSync(file).isFile()){res.writeHead(404).end();return;}
 const reply=()=>{res.setHeader("Content-Type",file.endsWith(".js")?"application/javascript":file.endsWith(".json")?"application/json":file.endsWith(".css")?"text/css":"text/html; charset=utf-8");
 res.end((corrupt&&pathname==="/search-index.json"||corruptMetadata&&pathname==="/search-metadata.json")?Buffer.from("{}"):fs.readFileSync(file));};
 if(pathname==="/search-index.json"){indexRequests++;setTimeout(reply,250);}else if(pathname==="/search-metadata.json"){metadataRequests++;setTimeout(reply,250);}else reply();
});
async function main(){
 await new Promise(r=>server.listen(0,"127.0.0.1",r));
 const url="http://127.0.0.1:"+server.address().port;
 const profile=fs.mkdtempSync(path.join(path.dirname(root),"lazy-chrome-"));
 const proc=spawn(chrome,["--headless=new","--remote-debugging-port=0","--user-data-dir="+profile,"--disable-background-networking","--disable-component-update","--disable-sync","--no-first-run","--no-default-browser-check","--window-size=390,800","about:blank"],{windowsHide:true,stdio:"ignore"});
 let socket;
 try{
  const port=await until(()=>{try{return fs.readFileSync(path.join(profile,"DevToolsActivePort"),"utf8").split(/\s+/)[0]}catch{return null;}});
  const pages=await (await fetch("http://127.0.0.1:"+port+"/json/list")).json();
  socket=new WebSocket(pages.find(p=>p.type==="page").webSocketDebuggerUrl);
  await new Promise((r,j)=>{socket.onopen=r;socket.onerror=j});let next=0;const calls=new Map();
  socket.onmessage=e=>{const m=JSON.parse(e.data);if(m.id&&calls.has(m.id)){calls.get(m.id)(m);calls.delete(m.id);}};
  const call=(method,params={})=>new Promise((r,j)=>{const id=++next;calls.set(id,m=>m.error?j(Error(JSON.stringify(m.error))):r(m.result));socket.send(JSON.stringify({id,method,params}));});
  const js=async expression=>{const v=await call("Runtime.evaluate",{expression,returnByValue:true});if(v.exceptionDetails)throw Error(JSON.stringify(v.exceptionDetails));return v.result.value;};
  const open=async()=>{await call("Page.navigate",{url});await until(()=>js('document.getElementById("doc-search-controls")?.disabled===false').catch(()=>false));};
  await open();await sleep(350);assert.equal(indexRequests,0);assert.equal(metadataRequests,0);
  await js('document.getElementById("doc-search-q").focus();document.getElementById("doc-search").requestSubmit()');await sleep(150);assert.equal(indexRequests,0);assert.equal(metadataRequests,0);
  await js('document.querySelector(".search-options").open=true;document.getElementById("doc-search-q").value="9999/SYN";document.getElementById("doc-search").requestSubmit();document.getElementById("doc-search-q").value="110/2025/UBTVQH15";document.getElementById("doc-search").requestSubmit()');
  await until(()=>js('[...document.querySelectorAll("#doc-search-results a")].some(a=>a.getAttribute("href")==="/documents/nq-110-2025-ubtvqh15/")'));
  assert.equal(metadataRequests,1);assert.equal(indexRequests,0);
  await js('document.getElementById("doc-search-q").value="";document.getElementById("doc-search-kind").value="Nghị quyết";document.getElementById("doc-search").requestSubmit()');
  await until(()=>js('document.querySelectorAll("#doc-search-results a").length>0'));assert.equal(indexRequests,0);assert.equal(metadataRequests,1);
  await js('document.getElementById("doc-search-kind").value="";document.getElementById("doc-search-q").value="ZZZNOTFOUND";document.getElementById("doc-search").requestSubmit();document.getElementById("doc-search-q").value="moi nguoi phu thuoc";document.getElementById("doc-search").requestSubmit()');
  const href=await until(()=>js('[...document.querySelectorAll("#doc-search-results a")].map(a=>a.getAttribute("href")).find(h=>h.includes("nq-110")&&h.endsWith("#d1"))'));
  assert.equal(indexRequests,1);assert.equal(metadataRequests,1);assert.ok(href.startsWith("/documents/"));
  await call("Page.navigate",{url:url+href});await until(()=>js('location.hash==="#d1"&&!!document.getElementById("d1")').catch(()=>false));assert.equal(indexRequests,1);
  corrupt=true;await open();await sleep(100);assert.equal(indexRequests,1);
  await js('document.getElementById("doc-search-q").value="moi nguoi phu thuoc";document.getElementById("doc-search").requestSubmit()');
  await until(()=>js('document.getElementById("doc-search-status").textContent.includes("Không tải hoặc xác minh")'));
  await js('document.getElementById("doc-search").requestSubmit()');await sleep(150);
  assert.equal(indexRequests,2);assert.equal(await js('document.querySelectorAll("#doc-search-results a").length'),0);
  corruptMetadata=true;await open();
  await js('document.getElementById("doc-search-q").value="110/2025/UBTVQH15";document.getElementById("doc-search").requestSubmit()');
  await until(()=>js('document.getElementById("doc-search-status").textContent.includes("Không tải hoặc xác minh")'));
  await js('document.getElementById("doc-search").requestSubmit()');await sleep(150);
  assert.equal(indexRequests,2);assert.equal(metadataRequests,2);assert.equal(await js('document.querySelectorAll("#doc-search-results a").length'),0);
  console.log("PASS 60 metadata parity cases; 390px headless: zero passive requests; filter/exact number metadata only; full-text shared full load; latest section; both corrupt indexes rejected/no retry.");
 }finally{if(socket)socket.close();proc.kill();server.close();}
}
main().catch(e=>{console.error(e);server.close();process.exitCode=1;});
