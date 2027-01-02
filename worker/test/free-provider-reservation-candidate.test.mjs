import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { Quota } from "../src/quota.js";
import { signedFreePlanMessage } from "../src/free-provider-hard-stop.js";
import { reserveFreeProviderCandidate } from "../src/free-provider-reservation-candidate.js";

test("offline Free hard-stop reservation requires independent custody and commits once without dispatch authority",async()=>{
  const now=Date.parse("2027-01-02T05:00:00Z"), clock=()=>now;
  const day="2027-01-02", oldDay="2027-01-01";
  function fixture(){
    const db=new DatabaseSync(":memory:");
    const sql={exec(q,...args){
      const stmt=db.prepare(q), values=/^\s*SELECT/i.test(q)?stmt.all(...args):(stmt.run(...args),[]);
      return {toArray:()=>values};
    }};
    const storage={sql,transactionSync(f){
      db.exec("BEGIN");try{const v=f();db.exec("COMMIT");return v;}catch(e){db.exec("ROLLBACK");throw e;}
    }};
    // Current Quota creates the real schema only in this ephemeral fixture.
    const q=new Quota({storage,blockConcurrencyWhile:f=>f()},{});
    return {db,storage,q};
  }
  const {db,storage,q}=fixture();
  const H=c=>c.repeat(64), keys=await crypto.subtle.generateKey({name:"ECDSA",namedCurve:"P-256"},true,["sign","verify"]);
  const pub=await crypto.subtle.exportKey("jwk",keys.publicKey), jwk={kty:pub.kty,crv:pub.crv,x:pub.x,y:pub.y};
  const pins={worker_deployment_id:"11111111-1111-1111-1111-111111111111",worker_version_id:"22222222-2222-2222-2222-222222222222",worker_release_sha256:H("a"),
    policy_sha256:H("b"),candidate_manifest_sha256:H("c"),document_version_sha256:H("d"),
    source_sha256:H("e"),prompt_sha256:H("f"),plan_evidence_sha256:H("9")};
  const receipt={schema:"FreeProviderHardStopV1",role:"ADMIN",
    account_sha256:"7caae03142e7e3263725909a4556235d484d3ef4006486aa462274dfd82b79d9",
    plan:"free",model:"@cf/aisingapore/gemma-sea-lion-v4-27b-it",worker:"vietlawopen-summary",...pins,
    provider_daily_cap_neurons:10000,meter_state:"unavailable",shared_headroom_verified:false,
    native_free_hard_stop_attested:true,native_binding_only_attested:true,model_free_available_attested:true,
    paid_path_absent_attested:true,utc_day:day,plan_observed_at_ms:now-1000,issued_at_ms:now-500,
    expires_at_ms:now+299000};
  const raw=JSON.stringify(receipt);
  const signature=Buffer.from(await crypto.subtle.sign({name:"ECDSA",hash:"SHA-256"},keys.privateKey,
    new TextEncoder().encode(signedFreePlanMessage(raw)))).toString("base64url");
  const trusted={reviewed_mode:"FreeProviderHardStopV1",admission:{status:"AdmittedImmutableSection",permission_reviewed:true,
    candidate_manifest_sha256:pins.candidate_manifest_sha256,document_version_sha256:pins.document_version_sha256,
    source_sha256:pins.source_sha256,prompt_sha256:pins.prompt_sha256},
    receipt_trust:{...pins,admin_public_jwk:jwk,admin_public_jwk_sha256:createHash("sha256").update(JSON.stringify(jwk)).digest("hex")},
    // Synthetic credentials only, not actual secrets or a provider connection.
    internal_secret:"i".repeat(43),admin_secret:"j".repeat(43)};
  const req={authorization:"Bearer "+trusted.internal_secret,source_sha256:pins.source_sha256,
    prompt_sha256:pins.prompt_sha256,dispatch_id:pins.prompt_sha256,receipt_raw:raw,receipt_signature:signature};
  const reserve=(r=req,t=trusted,c=clock)=>reserveFreeProviderCandidate(r,t,storage,c);
  const count=()=>db.prepare("SELECT COUNT(*) AS n FROM reservation").get().n;

  // Ordinary path still needs a numeric fresh proof; no real request here.
  assert.equal(q.reserve({source_sha256:req.source_sha256,prompt_sha256:req.prompt_sha256,dispatch_id:req.dispatch_id},now).status,503);
  storage.sql.exec("INSERT INTO one_shot_claim(id,binding_sha256,claimed_ms) VALUES(?,?,?)",H("1"),H("2"),now-86400000);
  storage.sql.exec("INSERT INTO reservation(id,day,source_sha256,prompt_sha256,reserved_ms) VALUES(?,?,?,?,?)",
    H("3"),oldDay,H("4"),H("5"),now-86400000);
  assert.equal((await reserve(req,{...trusted,reviewed_mode:"OFF"})).reason,"MODE_OFF");
  assert.equal((await reserve(req,{...trusted,admission:{...trusted.admission,status:"CandidateOnly"}})).reason,"NOT_ADMITTED");
  assert.equal((await reserve({...req,authorization:"Bearer "+trusted.admin_secret})).reason,"INTERNAL_AUTH");
  assert.equal((await reserve({...req,receipt_signature:"A".repeat(86)})).reason,"PLAN_RECEIPT_INVALID");
  assert.equal((await reserve(req,trusted,()=>receipt.expires_at_ms)).reason,"PLAN_RECEIPT_INVALID");
  assert.equal(count(),1);
  assert.equal(db.prepare("SELECT COUNT(*) AS n FROM day_budget").get().n,0);

  const held=fixture();
  held.storage.sql.exec("INSERT INTO day_budget(day,consumed_highwater) VALUES(?,?)",day,8900);
  assert.equal((await reserveFreeProviderCandidate(req,trusted,held.storage,clock)).reason,"LOCAL_CAP");
  assert.equal(held.db.prepare("SELECT COUNT(*) AS n FROM reservation").get().n,0);
  assert.equal(held.db.prepare("SELECT reserved FROM day_budget WHERE day=?").get(day).reserved,0);
  held.db.close();

  let clockReads=0;
  assert.equal((await reserve(req,trusted,()=>++clockReads<3?now:receipt.expires_at_ms)).reason,"PLAN_RECEIPT_EXPIRED");
  assert.equal(count(),1);
  const committed=await reserve();
  assert.equal(committed.status,"ReservationCommittedCandidateOnly");
  assert.equal(committed.plan_receipt_sha256,createHash("sha256").update(raw).digest("hex"));
  assert.equal(committed.reserved_neurons,160);
  assert.equal(committed.reservation_committed,true);
  assert.equal(committed.dispatch_authorized,false);
  assert.equal(committed.meter_state,"unavailable");
  assert.equal(committed.shared_headroom_verified,false);
  const budget=db.prepare("SELECT reserved,proof_ms,consumed_highwater FROM day_budget WHERE day=?").get(day);
  assert.equal(budget.reserved,160);
  assert.equal(budget.proof_ms,-1); // no substitute numerical-proof timestamp
  assert.equal(budget.consumed_highwater,0); // local default, not measured use
  assert.equal(count(),2);
  assert.equal((await reserve()).reason,"DUPLICATE");
  assert.equal(count(),2);
  assert.equal(db.prepare("SELECT id FROM one_shot_claim").get().id,H("1"));
  assert.equal(q.finish({reservation_id:req.dispatch_id,outcome:"authorization"},now).status,200);
  assert.equal((await reserve()).reason,"AUTH_BLOCK");
  assert.equal(db.prepare("SELECT reserved FROM day_budget WHERE day=?").get(day).reserved,160); // no refund
  db.close();
});
