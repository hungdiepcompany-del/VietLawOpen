import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createHandler, MODEL, rawPrompt } from "../src/index.js";
const hash = text => createHash("sha256").update(text).digest("hex");
const token = "x".repeat(48);
const adminToken = "a".repeat(48);
const text = "Văn bản giả lập thử kiểm tra.";
const version = "1".repeat(64), anchor = "d1-k1";
const sourceHash = hash(JSON.stringify([version,anchor,text]));
const promptHash = hash(rawPrompt(text,anchor,version));
const admitted = {
  [sourceHash]: {
    text, document_version_sha256:version, anchor, permission_reviewed: true, tokenizer_model: MODEL, tokenizer_revision: "a".repeat(40),
    prompt_sha256: promptHash, verified_prompt_tokens: 100,
  },
};
function request(body = JSON.stringify({ source_sha256: sourceHash }), auth = token, path = "/summarize") {
  return new Request("https://worker.invalid" + path, {
    method: "POST", headers: { authorization: "Bearer " + auth, "content-type": "application/json" }, body,
  });
}
function env() {
  const events = [];
  return {
    events, INTERNAL_BEARER_SECRET: token, ADMIN_BEARER_SECRET: adminToken, ENABLE_INFERENCE: "true", ACCOUNT_PLAN_VERIFIED: "FREE",
    QUOTA: { idFromName: name => name, get: () => ({
      async fetch(req) {
        events.push([new URL(req.url).pathname, await req.json()]);
        return new Response(JSON.stringify({ reservation_id: promptHash }), { status: 200 });
      },
    })},
    AI: { async run(model, options) {
      events.push(["AI", model, options]);
      return { choices: [{ message: { content: JSON.stringify({bullets:[{text:"Mẫu",anchor,exact_supporting_quote:text}]}) }, finish_reason: "stop" }],
        usage: { prompt_tokens: 100, completion_tokens: 10 } };
    }},
  };
}
test("auth/config/empty allowlist and malformed inputs never reach quota or AI", async () => {
  const e = env();
  assert.equal((await createHandler(admitted).fetch(request(undefined, "z".repeat(48)), e)).status, 401);
  assert.equal((await createHandler(admitted).fetch(request(undefined, token, "/proof"), e)).status, 404);
  assert.equal((await createHandler().fetch(request(), e)).status, 503);
  for (const body of [
    '{"source_sha256":"' + sourceHash + '","text":"arbitrary"}',
    '{"source_sha256":"' + sourceHash + '","source_sha256":"' + sourceHash + '"}',
    JSON.stringify({source_sha256: "f".repeat(64)}),
    " ".repeat(140),
  ]) {
    assert.notEqual((await createHandler(admitted).fetch(request(body), e)).status, 200);
  }
  assert.equal((await createHandler(admitted).fetch(request(), { ...e, ENABLE_INFERENCE: "false" })).status, 503);
  assert.equal((await createHandler(admitted).fetch(request(), { ...e, ACCOUNT_PLAN_VERIFIED: "PAID" })).status, 503);
  const bad = { [sourceHash]: { ...admitted[sourceHash], verified_prompt_tokens: undefined } };
  assert.equal((await createHandler(bad).fetch(request(), e)).status, 503);
  assert.deepEqual(e.events, []);
});
test("reserve precedes fixed-model bounded inference and finish precedes draft", async () => {
  const e = env();
  const result = await createHandler(admitted).fetch(request(), e);
  assert.equal(result.status, 200);
  assert.equal((await result.json()).status, "DraftUnverified");
  assert.deepEqual(e.events.map(item => item[0]), ["/reserve", "AI", "/finish"]);
  assert.deepEqual(e.events[0][1], { source_sha256: sourceHash, prompt_sha256: promptHash, dispatch_id: promptHash });
  assert.equal(e.events[1][1], MODEL);
  assert.equal(e.events[1][2].max_tokens, 500);
  assert.equal(e.events[1][2].raw, true);
  assert.deepEqual(e.events[2][1], { reservation_id: promptHash, outcome: "success" });
});
test("duplicate or exhausted reservation does not call AI; mismatched usage defers", async () => {
  const e = env();
  e.QUOTA.get = () => ({ fetch: async () => new Response("duplicate", { status: 409 }) });
  assert.equal((await createHandler(admitted).fetch(request(), e)).status, 503);
  assert.deepEqual(e.events, []);

  const f = env();
  f.AI.run = async () => ({ choices: [{ message: {content: "draft"}, finish_reason: "stop" }],
    usage: { prompt_tokens: 101, completion_tokens: 10 } });
  assert.equal((await createHandler(admitted).fetch(request(), f)).status, 503);
  assert.equal(f.events.at(-1)[1].outcome, "uncertain");
});

test("operator proof is separate, fresh and never triggers inference", async () => {
  const e = env();
  const checked_at = new Date().toISOString();
  const body = JSON.stringify({ day: checked_at.slice(0, 10), checked_at, plan: "free",
    model: MODEL, consumed_neurons: 1234, account_plan_verified_free: true, model_available: true });
  assert.equal((await createHandler(admitted).fetch(request(body, token, "/admin/proof"), e)).status, 401);
  assert.equal((await createHandler(admitted).fetch(request(undefined, adminToken), e)).status, 401);
  assert.equal((await createHandler(admitted).fetch(request(body, adminToken, "/admin/proof"),
    {...e, ADMIN_BEARER_SECRET: token})).status, 401);
  assert.equal((await createHandler(admitted).fetch(request(body + "junk", adminToken, "/admin/proof"), e)).status, 400);
  assert.equal((await createHandler(admitted).fetch(request(body, adminToken, "/admin/proof"), e)).status, 200);
  assert.deepEqual(e.events.map(item => item[0]), ["/proof"]);
  assert.deepEqual(e.events[0][1], JSON.parse(body));
});

test("version/anchor binding and exact quote are enforced, no fabricated draft",async()=>{
  const e=env();
  const changed={[sourceHash]:{...admitted[sourceHash],anchor:"d2"}};
  assert.equal((await createHandler(changed).fetch(request(),e)).status,503);
  assert.deepEqual(e.events,[]);
  e.AI.run=async()=>({choices:[{message:{content:JSON.stringify({bullets:[{text:"claim",anchor,exact_supporting_quote:"not in source"}]})},finish_reason:"stop"}],usage:{prompt_tokens:100,completion_tokens:10}});
  assert.equal((await createHandler(admitted).fetch(request(),e)).status,503);
  assert.equal(e.events.at(-1)[1].outcome,"uncertain");
});
