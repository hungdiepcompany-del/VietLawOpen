// Read-only emitter. Run at repository root; prints the manifest or one exact module.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
const prior = "8415d49e0cb0edc0b1c31ef26216a0102f338fb7";
const before = "a2cd389408db9e1f6b8231428fbaf77d15661d71";
const stage = "de41506daef3f8f272d89abca7340a069b012142";
const get = (rev, name) => execFileSync("git", ["cat-file", "blob", rev + ":worker/src/" + name]);
const hash = b => createHash("sha256").update(b).digest("hex");
function one(text, marker) {
  const pos = text.indexOf(marker);
  if (pos < 0 || pos !== text.lastIndexOf(marker)) throw Error("ambiguous receipt-only boundary");
  return pos;
}
const frozen = get(before,"index.js").toString("utf8");
const a = one(frozen, "import { receiptModeConfigured,");
const b = frozen.indexOf("\n", a) + 1;
const c = one(frozen, "      if(receiptModeConfigured(env)){");
const d = one(frozen, '      if (url.search || request.method !== "POST" ||');
if (!(a < b && b <= c && c < d)) throw Error("unexpected source layout");
const additions = [frozen.slice(a,b), frozen.slice(c,d)];
function strip(input) {
  let src = input.toString("utf8");
  for (const part of additions) {
    const pos = one(src,part);
    src = src.slice(0,pos) + src.slice(pos+part.length);
  }
  return Buffer.from(src,"utf8");
}
if (!strip(get(before,"index.js")).equals(get(prior,"index.js"))) throw Error("prior source reproduction mismatch");
const modules = new Map([
  ["admitted.js", get(prior,"admitted.js")],
  ["index.js", strip(get(stage,"index.js"))],
  ["one-shot.js", get(stage,"one-shot.js")],
  ["quota.js", get(prior,"quota.js")],
]);
if (!get(before,"admitted.js").equals(modules.get("admitted.js")) ||
    !get(stage,"admitted.js").equals(modules.get("admitted.js")) ||
    !get(before,"one-shot.js").equals(get(prior,"one-shot.js")) ||
    !get(before,"quota.js").equals(get(stage,"quota.js"))) throw Error("unexpected stage delta");
for (const bytes of modules.values()) {
  if (bytes.includes(Buffer.from("receipt-read.js"))) throw Error("unexpected receipt-only dependency");
}
const manifest = [...modules].map(([name,bytes])=>name+" "+bytes.length+" "+hash(bytes)+"\n").join("");
if (hash(manifest) !== "31dcbe4d99a11b9fa4b18c60db67a7ced415f20dc823702cb4ad66ab70abc47f") throw Error("candidate manifest mismatch");
const args = process.argv.slice(2);
if (args.length === 0) process.stdout.write(manifest);
else if (args.length === 1 && modules.has(args[0])) process.stdout.write(modules.get(args[0]));
else throw Error("usage: node worker/tools/emit-signed-stage.mjs [admitted.js|index.js|one-shot.js|quota.js]");
