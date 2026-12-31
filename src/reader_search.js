"use strict";
// This file is safe for node parity tests and browser use; no query is sent over the network.
const ReaderSearch = (() => {
  const norm = s => s.normalize("NFC").toLowerCase().trim().split(/\s+/u).join(" ");
  const fold = s => s.normalize("NFD").replace(/\p{M}/gu,"").replace(/đ/g,"d");
  const words = s => (s.match(/[\p{L}\p{N}\p{M}]+/gu)||[]).map(norm);
  const number = s => {
    const n=norm(s).replace(/ *([/-]) */g,"$1");
    return /^[0-9]+\/(?:[\p{L}\p{N}-]+\/)*[\p{L}\p{N}-]+$/u.test(n)?n:null;
  };
  const date = s => {
    if(!/^\d{4}-\d{2}-\d{2}$/.test(s)||s.startsWith("0000"))return false;
    const d=new Date(s+"T00:00:00Z");return !Number.isNaN(+d)&&d.toISOString().slice(0,10)===s;
  };
  const route = r => /^\/documents\/[a-z0-9-]+\/(?:index\.html)?$/.test(r);
  const anchor = a => /^[A-Za-z0-9_-]{1,128}$/.test(a);
  const phrase = (hay,q) => hay.some((_,i)=>q.every((w,j)=>hay[i+j]===w));
  const score = (t,exact,folded) => {
    const terms=new Set(t.folded);if(!folded.every(w=>terms.has(w)))return null;
    const e=new Set(t.exact);return [...new Set(exact)].filter(w=>e.has(w)).length;
  };
  function excerpt(s,folded){
    const m=[...s.matchAll(/[\p{L}\p{N}\p{M}]+/gu)].find(x=>folded.includes(fold(norm(x[0]))));
    const start=m?Math.max(0,[...s.slice(0,m.index)].length-31):0;
    return [...s].slice(start,start+200).join("");
  }
  function evidence(d,sec){
    if(!Object.hasOwn(d,"source_components"))return {source_pdf:d.source_pdf,pdf_sha256:d.pdf_sha256};
    const parts=d.source_components, hex=h=>typeof h==="string"&&/^[a-f0-9]{64}$/.test(h);
    if(Object.hasOwn(d,"source_pdf")||Object.hasOwn(d,"pdf_sha256")||
      !Array.isArray(parts)||parts.length!==2||!parts.every((p,i)=>p&&p.component===["main","annex"][i]&&
      typeof p.source_pdf==="string"&&p.source_pdf.startsWith("https://")&&hex(p.pdf_sha256)&&Number.isSafeInteger(p.page_count)&&p.page_count>0)||
      parts[0].source_pdf===parts[1].source_pdf||parts[0].pdf_sha256===parts[1].pdf_sha256)throw Error("Nguồn thành phần không hợp lệ.");
    const p=sec?parts.find(x=>x.component===sec.source_component):parts[0];
    if(!p||(sec&&(sec.source_pdf!==p.source_pdf||sec.pdf_sha256!==p.pdf_sha256||
      !Array.isArray(sec.physical_pages)||!sec.physical_pages.length||!sec.physical_pages.every((v,i,a)=>
        Number.isSafeInteger(v)&&v>=1&&v<=p.page_count&&(i===0||a[i-1]<v)))))throw Error("Nguồn đoạn trích không khớp.");
    return {source_component:p.component,source_pdf:p.source_pdf,pdf_sha256:p.pdf_sha256,physical_pages:sec?sec.physical_pages:[]};
  }
  function search(index,filters){
    const kind=filters.kind||"", raw=filters.q||"", issuer=filters.issuer||"", from=filters.from||"", through=filters.through||"";
    if([...raw].length>200||[...issuer].length>200||[...kind].length>200)throw Error("Từ khóa tối đa 200 ký tự.");
    if((from&&!date(from))||(through&&!date(through))||(from&&through&&from>through))throw Error("Khoảng ngày không hợp lệ.");
    const q=norm(raw), exact=words(q), folded=exact.map(fold), af=fold(norm(issuer)), n=number(q);
    if(exact.length>12)throw Error("Tối đa 12 từ.");
    if(q&&!exact.length)throw Error("Nhập từ khóa hợp lệ.");
    if(!q&&!af&&!from&&!through&&!kind)return {guidance:true,hits:[]};
    if(index.index_kind==="metadata"&&q&&n===null)throw Error("full-text index required");
    const hits=[];
    for(const d of index.rows){
      if(!route(d.route)||d.current_status!=="unknown")continue;
      if((kind&&d.kind!==kind)||(af&&d.issuer_folded!==af)||(from&&(!d.issued_on||d.issued_on<from))||(through&&(!d.issued_on||d.issued_on>through)))continue;
      let rank=0,s=0,matched=null;
      if(n!==null){if(number(d.number)!==n)continue;}
      else if(!exact.length)rank=5;
      else{
        const t=score(d.title_terms,exact,folded);
        if(t!==null){s=t;rank=phrase(d.title_terms.exact,exact)?1:phrase(d.title_terms.folded,folded)?2:3;}
        else{
          rank=4;let best=-1;
          for(const sec of d.sections){const v=score(sec.terms,exact,folded);if(v!==null&&v>best&&anchor(sec.anchor)){best=v;matched=sec;}}
          if(!matched)continue;s=best;
        }
      }
      hits.push({...evidence(d,matched),doc_key:d.doc_key,number:d.number,title:d.title,issuer:d.issuer,issued_on:d.issued_on,current_status:d.current_status,version_id:d.version_id,rank,score:s,anchor:matched?matched.anchor:null,snippet:matched?excerpt(matched.text,folded):d.title,href:d.route+(matched?"#"+matched.anchor:"")});
    }
    const cmp=(a,b)=>a<b?-1:a>b?1:0;
    hits.sort((a,b)=>a.rank-b.rank||b.score-a.score||cmp(b.issued_on||"",a.issued_on||"")||cmp(a.doc_key,b.doc_key));
    return {guidance:false,hits};
  }
  // Verify exact immutable index bytes before interpreting legal search data.
  // Bounded streaming read stops oversized bodies; static catalog remains usable.
  async function loadIndex(response,release,expectedHash,mode="full"){
    const hex=s=>typeof s==="string"&&/^[a-f0-9]{64}$/.test(s),limit=mode==="metadata"?128*1024:4*1024*1024;
    if(!response.ok||!hex(release)||!hex(expectedHash)||!globalThis.crypto?.subtle||!response.body)throw Error("index");
    const declared=response.headers.get("content-length");
    if(declared!==null&&(!/^\d+$/.test(declared)||Number(declared)>limit))throw Error("size");
    const stream=response.body.getReader(),chunks=[];let total=0;
    try{
      for(;;){const {done,value}=await stream.read();if(done)break;
        if(!(value instanceof Uint8Array)||value.byteLength>limit-total)throw Error("size");
        total+=value.byteLength;chunks.push(value);
      }
    }catch(e){await stream.cancel().catch(()=>{});throw e;}finally{stream.releaseLock();}
    const bytes=new Uint8Array(total);let offset=0;for(const chunk of chunks){bytes.set(chunk,offset);offset+=chunk.byteLength;}
    const actual=Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256",bytes)),b=>b.toString(16).padStart(2,"0")).join("");
    if(actual!==expectedHash)throw Error("digest");
    const v=JSON.parse(new TextDecoder("utf-8",{fatal:true}).decode(bytes));
    if(v.schema_version!==(mode==="metadata"?1:2)||v.release_id!==release||!Array.isArray(v.rows)||!v.rows.length||v.rows.length>256||v.rows.some(d=>!d||typeof d.kind!=="string"||!d.kind||d.kind.length>200))throw Error("schema");
    if(mode==="metadata"){
      const seen=new Set(),routes=new Set(),str=x=>typeof x==="string"&&!!x;
      if(v.index_kind!=="metadata"||v.rows.some(d=>{
        const bad=!str(d.doc_key)||seen.has(d.doc_key)||!route(d.route)||routes.has(d.route)||
          !str(d.title)||!str(d.number)||!str(d.issuer)||!str(d.issuer_folded)||!hex(d.version_id)||
          !(d.issued_on===null||typeof d.issued_on==="string"&&date(d.issued_on))||
          d.current_status!=="unknown"||!str(d.source_url)||!d.source_url.startsWith("https://")||
          Object.hasOwn(d,"sections")||Object.hasOwn(d,"title_terms");
        if(!bad){seen.add(d.doc_key);routes.add(d.route);}
        if(!Object.hasOwn(d,"source_components"))
          return bad||!str(d.source_pdf)||!d.source_pdf.startsWith("https://")||!hex(d.pdf_sha256);
        evidence(d,null);return bad;
      }))throw Error("metadata schema");
    } else if(Object.hasOwn(v,"index_kind"))throw Error("schema");
    return v;
  }
  function mount(){
    const form=document.getElementById("doc-search");if(!form)return;
    const get=id=>document.getElementById("doc-search-"+id), status=get("status"), list=get("results"), more=get("more");
    let full=null,metadata=null,hits=[],shown=0;
    const append=(tag,text,parent)=>{const n=document.createElement(tag);n.textContent=text;parent.append(n);return n;};
    const show=()=>{
      for(const h of hits.slice(shown,shown+20)){
        const li=append("li","",list);const a=append("a",h.number+" · "+h.title,li);a.href=h.href;
        append("p",h.issuer+" · "+(h.issued_on||"Chưa rõ ngày ban hành")+" · Hiệu lực hiện tại: chưa xác định",li);
        if(h.source_component)append("p",(h.source_component==="annex"?"Tệp phụ lục":"Tệp văn bản chính")+(h.physical_pages.length?" · Trang PDF "+h.physical_pages.join(", "):""),li);
        if(h.anchor)append("p",h.snippet,li);
      }
      shown=Math.min(shown+20,hits.length);more.hidden=shown>=hits.length;
      status.textContent=hits.length?("Hiển thị "+shown+"/"+hits.length+" kết quả trong nguồn đã đối chiếu."):"Không tìm thấy văn bản phù hợp trong nguồn đã đối chiếu.";
    };
    const guidance="Nhập từ khóa hoặc chọn bộ lọc.";
    const failure="Không tải hoặc xác minh được chỉ mục. Bạn vẫn có thể đọc danh mục văn bản bên dưới.";
    const filters=()=>({kind:get("kind").value,q:get("q").value,issuer:get("issuer").value,from:get("from").value,through:get("through").value});
    const pending={}; let requestId=0, activeSubmit=0, kindsReady=false;
    // Cache the one promise (including a failed verification). A reload is
    // the explicit retry boundary; neither concurrent submits nor toggles retry.
    const ensureIndex=mode=>{
      if(full)return Promise.resolve(full);
      if(mode==="metadata"&&metadata)return Promise.resolve(metadata);
      if(!pending[mode]){
        status.textContent="Đang tải chỉ mục văn bản.";
        const small=mode==="metadata";
        pending[mode]=fetch(small?"/search-metadata.json":"/search-index.json",{credentials:"same-origin",redirect:"error"})
          .then(r=>loadIndex(r,form.dataset.release,small?form.dataset.metadataSha:form.dataset.indexSha,mode)).then(v=>{
            if(!kindsReady){
              for(const k of [...new Set(v.rows.map(d=>d.kind))].sort()){const opt=document.createElement("option");opt.value=k;opt.textContent=k;get("kind").appendChild(opt);}
              get("kind").disabled=false;kindsReady=true;
            }
            if(small)metadata=v;else full=v;
            return v;
          });
      }
      return pending[mode];
    };
    more.addEventListener("click",show);
    const details=form.querySelector(".search-options");
    details.addEventListener("toggle",()=>{
      if(details.open&&!kindsReady){
        const mark=requestId, ownsStatus=!activeSubmit;
        ensureIndex("metadata").then(()=>{if(mark===requestId&&ownsStatus)status.textContent=guidance;})
          .catch(()=>{if(mark===requestId&&ownsStatus)status.textContent=failure;});
      }
    });
    form.addEventListener("submit",async ev=>{
      ev.preventDefault();const mark=++requestId, chosen=filters();activeSubmit=0;
      list.replaceChildren();more.hidden=true;shown=0;hits=[];
      if(!Object.values(chosen).some(x=>x.trim())){status.textContent=guidance;return;}
      let index;
      try{
        activeSubmit=mark;
        const q=norm(chosen.q);
        index=await ensureIndex(!q||number(q)!==null?"metadata":"full");
      }catch(_){if(mark===requestId){activeSubmit=0;status.textContent=failure;}return;}
      if(mark!==requestId)return;activeSubmit=0;
      try{
        const ans=search(index,chosen);hits=ans.hits;
        if(ans.guidance){status.textContent=guidance;return;}show();
      }catch(e){status.textContent=e.message;}
    });
    get("kind").disabled=true;
    get("controls").disabled=false;
    status.textContent=guidance;
  }
  return {search,mount,loadIndex};
})();
if(typeof module!=="undefined"&&module.exports)module.exports=ReaderSearch;
if(typeof document!=="undefined")ReaderSearch.mount();
