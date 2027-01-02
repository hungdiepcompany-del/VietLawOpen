// Narrow candidate screening for the private volatile Gazette session only.
// Unknown/mixed title vocabulary or slug mismatch is discarded, never guessed.
import {createHash} from "node:crypto";
const sha=x=>createHash("sha256").update(x).digest("hex");
const prefix="https://congbao.chinhphu.vn/van-ban/";
const norm=s=>s.normalize("NFD").replace(/\p{M}/gu,"").replace(/đ/giu,"d").toLowerCase();
const titlePrefix=/^(Nghị định)(?: số)? (\d{1,4}\/20\d{2}\/NĐ-CP)(?::|\s|$)|^(Thông tư)(?: số)? (\d{1,4}\/20\d{2}\/TT-(?:BTC|BTP|BGDĐT|BYT|BXD|BNNMT|BKHCN|BNV|BCT|BVHTTDL|BCA|BQP|NHNN))(?::|\s|$)|^(Luật)(?: số)? (\d{1,4}\/20\d{2}\/QH1[56])(?::|\s|$)/u;
const words=new Set("ve quy dinh chi tiet mot so dieu va bien phap thi hanh luat sua doi bo sung cua nghi dinh thong tu huong dan thuc hien chinh sach thue phi le gia tri tang thu nhap doanh nghiep ca kinh doanh hoat dong thuoc linh vuc quan ly su dung dat dai tai nguyen moi truong bao ve lao dong viec lam an toan ve sinh xay dung dau tu cong ngan sach nha nuoc tai chinh ke toan hai quan thuong mai giao thong van tai y te giao duc dao tao bao hiem xa hoi phat trien khoa hoc cong nghe chuyen doi so".split(" "));
function screened(raw){
  let c;try{c=JSON.parse(raw);}catch{return false;}
  if(!c||c.schema!==1||c.source!=="gazette_rss"||c.kind!=="gazette_notice_candidate_only"||
     c.legal_status!=="unverified"||Object.keys(c).length!==7||typeof c.title!=="string"||
     typeof c.notice_url!=="string"||typeof c.rss_published_raw!=="string")return false;
  const m=c.title.match(titlePrefix);if(!m)return false;
  const tail=c.title.slice(m[0].length).trim();
  const reviewedFinancePhrase=tail==="về Báo cáo tài chính nhà nước"||tail==="về báo cáo tài chính nhà nước";
  if(!reviewedFinancePhrase&&tail!==tail.toLowerCase())return false; // no arbitrary proper names
  // Only finite generic regulatory vocabulary; names, appointments, unusual
  // punctuation, arbitrary numbers, unknown abbreviations and mixed text fail.
  const t=norm(tail).replace(/[.,;:()–-]/gu," ").trim();
  if(!t||!/^[a-z]+(?:\s+[a-z]+)*$/u.test(t)||(!reviewedFinancePhrase&&!t.split(/\s+/u).every(x=>words.has(x))))return false;
  if(/\b(?:ca nhan|bo nhiem|mien nhiem|ky luat|khen thuong|phong tang)\b/u.test(t))return false;
  const slug=norm(c.title).replace(/[^a-z0-9]+/gu,"-").replace(/^-|-$/gu,"");
  const path=c.notice_url.startsWith(prefix)?c.notice_url.slice(prefix.length):"";
  // Require title-consistent safe slug, optionally publisher's numeric suffix.
  const numberSlug=norm(m[0]).replace(/[^a-z0-9]+/gu,"-").replace(/^-|-$/gu,"");
  // Observed Gazette record shape: normalized type+number + independent
  // Gazette record ID .htm. This ID is NOT the Government registry docid.
  const officialShape=path.startsWith(numberSlug+"-")&&/^[1-9]\d{0,8}\.htm$/u.test(path.slice(numberSlug.length+1));
  if(path!==slug&&!(path.startsWith(slug+"-")&&/^\d{1,9}$/u.test(path.slice(slug.length+1)))&&!officialShape)return false;
  if(!/^(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun), \d{1,2} (?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) 20\d{2} \d{2}:\d{2}:\d{2} (?:GMT|[+-]\d{4})$/u.test(c.rss_published_raw))return false;
  return true;
}
export function createVolatileGazetteQueue(deadline, now=()=>Math.floor(Date.now()/1000)){
  if(!Number.isSafeInteger(deadline)||deadline<=now()||deadline-now()>3600)throw Error("queue_deadline");
  let batch=null,closed=false;
  function dispose(){closed=true;batch=null;clearTimeout(timer);}
  const timer=setTimeout(dispose,Math.max(1,(deadline-now())*1000));timer.unref();
  const live=()=>!closed&&now()<deadline;
  return Object.freeze({
    accept(parsed){if(!live()||batch!==null||!Array.isArray(parsed?.metadata_json)||parsed.metadata_json.length>50)throw Error("queue_scope");
      const safe=parsed.metadata_json.filter(screened);
      if(!safe.length){dispose();throw Error("no_eligible_candidate");}
      batch=safe;
      return {metadata_json:[...safe],next_cursor_sha256:sha(JSON.stringify(safe))};},
    count(){return live()&&batch?batch.length:0;},
    // Explicit supervised review only. No persistence or automatic link following.
    review(index){if(!live()||!batch||!Number.isSafeInteger(index)||index<0||index>=batch.length)return null;
      const c=JSON.parse(batch[index]);return {title:c.title,notice_url:c.notice_url,rss_published_raw:c.rss_published_raw,
        attribution:"Cục Thông tin và Truyền thông Chính phủ (congbao.chinhphu.vn)",legal_status:"unverified"};},
    close:dispose
  });
}
