import test from "node:test";
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {mkdtemp,writeFile,readFile,rm,chmod} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {spawnSync} from "node:child_process";
import {fileURLToPath} from "node:url";
import {TRIAL_ACCOUNT,TRIAL_MODEL,TRIAL_WORKER} from "../src/normal-free-trial.js";
import {TRIAL_POLICY,TRIAL_MANIFEST,TRIAL_SOURCE,TRIAL_VERSION,TRIAL_PROMPT} from "../src/normal-trial-admitted.js";
test("version-only native launcher uses exact prior bindings and one mock upload, never deploys",async t=>{
  const accountId=process.env.VIETLAW_TEST_CT_ACCOUNT_ID,namespaceId=process.env.VIETLAW_TEST_CT_NAMESPACE_ID;
  if(!accountId||!namespaceId){t.skip("exact nonsecret scoped resource fixtures not supplied");return;}
  const H=v=>createHash("sha256").update(v).digest("hex"),release="2d381b7d886f772a28b80e92eec65293ab98993ab1030fca6a495c612460611e";
  assert.equal(H("cf-account:"+accountId),TRIAL_ACCOUNT);
  const old="32f788cd-628a-454c-a713-adf488cca906",deployment="e33f847a-8a36-4101-acf3-10a3328c1b7e",next="33333333-3333-3333-3333-333333333333";
  const key=await crypto.subtle.generateKey({name:"ECDSA",namedCurve:"P-256"},false,["sign","verify"]);
  const x=await crypto.subtle.exportKey("jwk",key.publicKey),jwk={kty:x.kty,crv:x.crv,x:x.x,y:x.y};
  const controlRaw=JSON.stringify({schema:1,reviewed:true,account_sha256:TRIAL_ACCOUNT,worker:TRIAL_WORKER,model:TRIAL_MODEL,
    policy_sha256:TRIAL_POLICY,candidate_manifest_sha256:TRIAL_MANIFEST,worker_release_sha256:release,source_sha256:TRIAL_SOURCE,
    prompt_sha256:TRIAL_PROMPT,document_version_sha256:TRIAL_VERSION,admin_public_jwk:jwk,admin_public_jwk_sha256:H(JSON.stringify(jwk))});
  const controlSha256=H(controlRaw);
  const dir=await mkdtemp(join(tmpdir(),"vietlaw-upload-mock-"));if(process.platform!=="win32")await chmod(dir,0o700);
  const token="synthetic-editor-no-network",bearer="m".repeat(43),entry=fileURLToPath(new URL("./normal-free-private-version-upload.mjs",import.meta.url));
  const mockSource=`import assert from "node:assert/strict";
    const root=${JSON.stringify("https://api.cloudflare.com/client/v4/accounts/"+accountId+"/workers/")};
    const old=${JSON.stringify(old)},dep=${JSON.stringify(deployment)},next=${JSON.stringify(next)},ns=${JSON.stringify(namespaceId)};
    const token=${JSON.stringify(token)},bearer=${JSON.stringify(bearer)},control=${JSON.stringify(controlRaw)},pin=${JSON.stringify(controlSha256)};
    const deploy=root+"scripts/vietlawopen-summary/deployments",versions=root+"workers/vietlawopen-summary/versions";
    let uploads=0; const json=(url,result,status=200)=>{const r=new Response(JSON.stringify({success:true,result}),{status,headers:{"content-type":"application/json"}});Object.defineProperty(r,"url",{value:url});return r;};
    globalThis.fetch=async(url,opt)=>{
      assert.equal(opt.headers.authorization,"Bearer "+token);assert.equal(opt.redirect,"error");
      if(url===deploy&&opt.method==="GET")return json(url,{deployments:[{id:dep,versions:[{version_id:old,percentage:100}]}]});
      if(url===versions+"/"+old&&opt.method==="GET")return json(url,{id:old,usage_model:"standard",compatibility_date:"2026-12-30",migration_tag:"v1",
        bindings:[{name:"AI",type:"ai"},{name:"QUOTA",type:"durable_object_namespace",namespace_id:ns,class_name:"Quota"},
          {name:"ADMIN_BEARER_SECRET",type:"secret_text"},{name:"INTERNAL_BEARER_SECRET",type:"secret_text"},
          {name:"ENABLE_INFERENCE",type:"plain_text",text:"false"},{name:"ACCOUNT_PLAN_VERIFIED",type:"plain_text",text:"UNVERIFIED"}]});
      assert.equal(url,versions);assert.equal(opt.method,"POST");uploads++;assert.equal(uploads,1);
      const body=JSON.parse(opt.body);assert.equal(body.modules.length,9);assert.equal(body.main_module,"index.js");
      assert.equal(body.usage_model,"standard");assert.equal(body.compatibility_date,"2026-12-30");assert.ok(!("migrations" in body));
      const by=new Map(body.bindings.map(x=>[x.name,x]));assert.equal(by.size,10);
      for(const name of ["AI","QUOTA","ADMIN_BEARER_SECRET"])assert.deepEqual(by.get(name),{name,type:"inherit",version_id:old});
      assert.deepEqual(by.get("INTERNAL_BEARER_SECRET"),{name:"INTERNAL_BEARER_SECRET",type:"secret_text",text:bearer});
      assert.equal(by.get("ENABLE_INFERENCE").text,"false");assert.equal(by.get("ACCOUNT_PLAN_VERIFIED").text,"UNVERIFIED");
      assert.equal(by.get("NORMAL_FREE_TRIAL_CONTROL_JSON").text,control);assert.equal(by.get("NORMAL_FREE_TRIAL_CONTROL_SHA256").text,pin);
      return json(url,{id:next},201);
    };`;
  const mock="data:text/javascript;base64,"+Buffer.from(mockSource).toString("base64");
  try{
    await writeFile(join(dir,"reviewed-upload-packet.json"),JSON.stringify({accountId,controlRaw,controlSha256,releaseSha256:release}),{mode:0o600});
    const args=["--import",mock,entry,"AUTHORIZED_ND466_VERSION_ONLY_V1"];
    const options={input:JSON.stringify({directory:dir,control_sha256:controlSha256,editor_token:token,internal_bearer:bearer}),encoding:"utf8",timeout:10000};
    const r=spawnSync(process.execPath,args,options);
    assert.equal(r.status,0,r.stderr);assert.equal(JSON.parse(r.stdout).version_id,next);
    const journal=(await readFile(join(dir,"version-upload-attempt.jsonl"),"utf8")).trim().split("\n").map(JSON.parse);
    assert.deepEqual(journal.map(x=>x.phase),["UPLOAD_STARTED","VERSION_UPLOADED_NOT_DEPLOYED"]);
    assert.ok(!r.stdout.includes(token)&&!r.stdout.includes(bearer)&&!JSON.stringify(journal).includes(bearer));
    const replay=spawnSync(process.execPath,args,options);assert.equal(replay.status,1);
    assert.match(replay.stderr,/NORMAL_VERSION_UPLOAD_HOLD_NO_RETRY/);
  }finally{await rm(dir,{recursive:true,force:true});}
});
