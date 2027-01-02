// Alternative ADMIN receipt validation. Verification alone is NOT admission, reservation,
// actual provider-meter proof or authorization to spend/dispatch.
const ACCOUNT = "7caae03142e7e3263725909a4556235d484d3ef4006486aa462274dfd82b79d9";
const MODEL = "@cf/aisingapore/gemma-sea-lion-v4-27b-it";
const WORKER = "vietlawopen-summary";
const SCHEMA = "FreeProviderHardStopV1";
const OLD_SOURCE = "9be2e0fc53e46cc81c08e50a44674e48cc4c889eb71aefa9182fbcb0ef55af15";
const OLD_VERSION = "098cda19b333ddf6f0ef0a3de52232f1f8dcc5d54ea559eaf76e573c5ebad884";
const PIN_FIELDS = [
  "worker_deployment_id", "worker_version_id", "worker_release_sha256", "policy_sha256",
  "candidate_manifest_sha256", "document_version_sha256", "source_sha256",
  "prompt_sha256", "plan_evidence_sha256",
];
const FIELDS = [
  "schema", "role", "account_sha256", "plan", "model", "worker",
  ...PIN_FIELDS, "provider_daily_cap_neurons", "meter_state",
  "shared_headroom_verified", "native_free_hard_stop_attested",
  "native_binding_only_attested", "model_free_available_attested",
  "paid_path_absent_attested", "utc_day", "plan_observed_at_ms",
  "issued_at_ms", "expires_at_ms",
];
const HASH = /^[0-9a-f]{64}$/;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const B64 = /^[A-Za-z0-9_-]+$/;
const MAX_TIME = 253402300799999;
const MAX_AGE = 300000;
const encoder = new TextEncoder();
const exact = (o, keys) => o !== null && typeof o === "object" && !Array.isArray(o) &&
  Object.keys(o).length === keys.length && keys.every(k => Object.hasOwn(o, k));
const hash = s => typeof s === "string" && HASH.test(s);
const timestamp = t => Number.isSafeInteger(t) && t >= 0 && t <= MAX_TIME;
const day = t => new Date(t).toISOString().slice(0, 10);

async function sha(s) {
  return Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", encoder.encode(s))),
    b => b.toString(16).padStart(2, "0")).join("");
}
function decode(s, n) {
  if (typeof s !== "string" || !B64.test(s) || s.length !== Math.ceil(n * 8 / 6)) return null;
  try {
    const raw = atob(s.replaceAll("-", "+").replaceAll("_", "/") + "=".repeat((4 - s.length % 4) % 4));
    if (raw.length !== n || btoa(raw).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "") !== s) return null;
    return Uint8Array.from(raw, c => c.charCodeAt(0));
  } catch { return null; }
}
function validPins(p) {
  return typeof p.worker_deployment_id === "string" && UUID.test(p.worker_deployment_id) &&
    typeof p.worker_version_id === "string" && UUID.test(p.worker_version_id) && p.worker_version_id !== p.worker_deployment_id &&
    PIN_FIELDS.slice(2).every(k => hash(p[k])) &&
    // Existing consumed NQ110 is not a new candidate. This denylist is
    // defense-in-depth only, never a replacement for the durable journal.
    p.source_sha256 !== OLD_SOURCE && p.document_version_sha256 !== OLD_VERSION;
}
export function signedFreePlanMessage(raw) {
  return JSON.stringify(["VietLawOpen/FreeProviderHardStopV1/ADMIN-plan-receipt", raw]);
}

/**
 * trust is a separate trusted control-plane input, NOT request/receipt data.
 * admin_public_jwk_sha256 must already be pinned independently; hash binding
 * alone does not authenticate whoever supplies trust. No controller is wired.
 * Receipt authenticity is only an ADMIN attestation about plan observation,
 * not live account entitlement, a fresh neuron meter or a provider guarantee.
 */
export async function verifyFreeProviderHardStopReceipt(raw, signature, trust, now) {
  try {
    if (!timestamp(now) || typeof raw !== "string" || raw.length > 4096) return null;
    if (!exact(trust, [...PIN_FIELDS, "admin_public_jwk", "admin_public_jwk_sha256"])) return null;
    // Snapshot trust before asynchronous operations.
    const expected = Object.fromEntries(PIN_FIELDS.map(k => [k, trust[k]]));
    const pin = trust.admin_public_jwk_sha256;
    const j = trust.admin_public_jwk;
    if (!validPins(expected) || !hash(pin) ||
        !exact(j, ["kty", "crv", "x", "y"]) || j.kty !== "EC" || j.crv !== "P-256" ||
        !decode(j.x, 32) || !decode(j.y, 32)) return null;
    const jwk = { kty: j.kty, crv: j.crv, x: j.x, y: j.y };
    const b = JSON.parse(raw);
    // Fixed order compact JSON forbids duplicate keys and ambiguous encodings.
    if (!exact(b, FIELDS) || FIELDS.some((k, i) => Object.keys(b)[i] !== k) ||
        JSON.stringify(b) !== raw || !validPins(b) ||
        PIN_FIELDS.some(k => b[k] !== expected[k]) ||
        b.schema !== SCHEMA || b.role !== "ADMIN" || b.account_sha256 !== ACCOUNT ||
        b.plan !== "free" || b.model !== MODEL || b.worker !== WORKER ||
        b.provider_daily_cap_neurons !== 10000 || b.meter_state !== "unavailable" ||
        b.shared_headroom_verified !== false || b.native_free_hard_stop_attested !== true ||
        b.native_binding_only_attested !== true || b.model_free_available_attested !== true ||
        b.paid_path_absent_attested !== true) return null;
    const observed = b.plan_observed_at_ms, issued = b.issued_at_ms, expires = b.expires_at_ms;
    if (!timestamp(observed) || !timestamp(issued) || !timestamp(expires) ||
        observed > issued || issued > now || now >= expires ||
        expires - observed > MAX_AGE || expires <= issued ||
        [observed, issued, now, expires].some(t => day(t) !== b.utc_day)) return null;
    const sig = decode(signature, 64);
    if (!sig || await sha(JSON.stringify(jwk)) !== pin) return null;
    const key = await crypto.subtle.importKey("jwk", jwk,
      { name: "ECDSA", namedCurve: "P-256" }, false, ["verify"]);
    if (!await crypto.subtle.verify({ name: "ECDSA", hash: "SHA-256" }, key, sig,
        encoder.encode(signedFreePlanMessage(raw)))) return null;
    return Object.freeze({
      status: "VerifiedPlanReceiptCandidateOnly",
      receipt_sha256: await sha(raw),
      plan_observed_at_ms: observed,
      expires_at_ms: expires,
      meter_state: "unavailable",
      shared_headroom_verified: false,
      reservation_committed: false,
      dispatch_authorized: false,
    });
  } catch {
    return null;
  }
}
