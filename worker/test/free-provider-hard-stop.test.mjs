import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { signedFreePlanMessage, verifyFreeProviderHardStopReceipt } from "../src/free-provider-hard-stop.js";

test("FreeProviderHardStopV1 verifies only scoped ADMIN plan receipt candidate", async () => {
  const now = Date.parse("2027-01-02T04:00:00Z");
  const key = await crypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, true, ["sign", "verify"]);
  const pub = await crypto.subtle.exportKey("jwk", key.publicKey);
  const jwk = { kty: pub.kty, crv: pub.crv, x: pub.x, y: pub.y };
  const pins = {
    worker_deployment_id: "11111111-1111-1111-1111-111111111111",
    worker_version_id: "22222222-2222-2222-2222-222222222222",
    worker_release_sha256: "a".repeat(64),
    policy_sha256: "b".repeat(64),
    candidate_manifest_sha256: "c".repeat(64),
    document_version_sha256: "d".repeat(64),
    source_sha256: "e".repeat(64),
    prompt_sha256: "f".repeat(64),
    plan_evidence_sha256: "9".repeat(64),
  };
  const trust = {
    ...pins,
    admin_public_jwk: jwk,
    admin_public_jwk_sha256: createHash("sha256").update(JSON.stringify(jwk)).digest("hex"),
  };
  const receipt = {
    schema: "FreeProviderHardStopV1", role: "ADMIN",
    account_sha256: "7caae03142e7e3263725909a4556235d484d3ef4006486aa462274dfd82b79d9",
    plan: "free", model: "@cf/aisingapore/gemma-sea-lion-v4-27b-it", worker: "vietlawopen-summary",
    ...pins, provider_daily_cap_neurons: 10000, meter_state: "unavailable",
    shared_headroom_verified: false, native_free_hard_stop_attested: true,
    native_binding_only_attested: true, model_free_available_attested: true,
    paid_path_absent_attested: true, utc_day: "2027-01-02",
    plan_observed_at_ms: now - 1000, issued_at_ms: now - 500, expires_at_ms: now + 299000,
  };
  const sign = async (raw, privateKey = key.privateKey) =>
    Buffer.from(await crypto.subtle.sign({ name: "ECDSA", hash: "SHA-256" }, privateKey,
      new TextEncoder().encode(signedFreePlanMessage(raw)))).toString("base64url");
  const raw = JSON.stringify(receipt);
  const sig = await sign(raw);
  const verify = (r, s, t = trust, n = now) => verifyFreeProviderHardStopReceipt(r, s, t, n);
  const good = await verify(raw, sig);
  assert.equal(good?.status, "VerifiedPlanReceiptCandidateOnly");
  assert.equal(good.receipt_sha256, createHash("sha256").update(raw).digest("hex"));
  assert.equal(good.meter_state, "unavailable");
  assert.equal(good.shared_headroom_verified, false);
  assert.equal(good.reservation_committed, false);
  assert.equal(good.dispatch_authorized, false);
  assert.ok(!Object.hasOwn(good, "consumed_neurons"));
  assert.equal(await verify(raw, sig, { ...trust, admin_public_jwk_sha256: "0".repeat(64) }), null);
  assert.equal(await verify(raw, sig, { ...trust, policy_sha256: "0".repeat(64) }), null);
  assert.equal(await verify(raw, sig, trust, receipt.expires_at_ms), null);
  const attacker = await crypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, true, ["sign", "verify"]);
  assert.equal(await verify(raw, await sign(raw, attacker.privateKey)), null);
  for (const change of [
    { account_sha256: "0".repeat(64) }, { plan: "paid" }, { role: "INTERNAL" },
    { model: "arbitrary-model" }, { worker: "other-worker" }, { native_binding_only_attested: false },
    { paid_path_absent_attested: false }, { shared_headroom_verified: true },
    { meter_state: "verified" }, { consumed_neurons: 0 },
    { plan_observed_at_ms: now - 1001 }, { issued_at_ms: now + 1 },
    { utc_day: "2027-01-01" },
    { worker_deployment_id: "33333333-3333-3333-3333-333333333333" },
    { worker_version_id: "44444444-4444-4444-4444-444444444444" },
  ]) {
    const changed = JSON.stringify({ ...receipt, ...change });
    assert.equal(await verify(changed, await sign(changed)), null);
  }
  const duplicate = raw.replace('"plan":"free"', '"plan":"free","plan":"free"');
  assert.equal(await verify(duplicate, await sign(duplicate)), null);
  const tampered = JSON.stringify({ ...receipt, expires_at_ms: now + 1 });
  assert.equal(await verify(tampered, sig), null);
  const midnight = Date.parse("2027-01-03T00:00:00Z");
  const crosses = JSON.stringify({ ...receipt, plan_observed_at_ms: midnight - 1000,
    issued_at_ms: midnight - 500, expires_at_ms: midnight + 1 });
  assert.equal(await verify(crosses, await sign(crosses), trust, midnight - 1), null);
  const oldVersion = "098cda19b333ddf6f0ef0a3de52232f1f8dcc5d54ea559eaf76e573c5ebad884";
  const old = JSON.stringify({ ...receipt, document_version_sha256: oldVersion });
  assert.equal(await verify(old, await sign(old), { ...trust, document_version_sha256: oldVersion }), null);
});
