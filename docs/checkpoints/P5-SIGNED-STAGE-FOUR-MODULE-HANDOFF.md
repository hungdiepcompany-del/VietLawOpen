# Signed deferred-stage candidate — offline handoff, 2026-12-31

**Source-only, not deployed; no inference authorization.** The work-branch Worker at `1e4d0d8ca9999e9feb88baf04b91e1254ffdf30e` has five modules. Both its entry point and quota module import `receipt-read.js`. Taking four verbatim HEAD files would not resolve imports. Taking the previous four files at `8415d49` would omit signed stage diagnostics. Do not reuse the old candidate or caller hashes.

## Four-module release bytes

From repository root, `node worker/tools/emit-signed-stage.mjs` prints the byte manifest; with one exact listed filename it emits those bytes to stdout (capture in binary mode, not Windows PowerShell text redirection). No network, provider, signing key, credentials, live binding, rollout or journal. Uses immutable committed Git blobs, not the working copy. The emitter subtracts the exact receipt-only import and separate route block present before the stage change from `index.js`; it verifies this subtraction reproduces the historical four-module entry point byte-for-byte on the pre-change revision. The stage changes to the signed route are retained. `quota.js` and `admitted.js` are byte-identical to the prior four-module candidate. No fifth module, extra API, quota schema or new accounting logic.

Canonical manifest, UTF-8 LF including final LF, SHA-256 **31dcbe4d99a11b9fa4b18c60db67a7ced415f20dc823702cb4ad66ab70abc47f**:

```text
admitted.js 1170 56a69862c7f5bd1d19ba96899c5383a94fdb5f38f0b2fdb7a61df3c8a34cf81a
index.js 16622 2c1784141f7d2eaabc3eedeb8a42e617064d24ffa76e670e3c2e897c8931e216
one-shot.js 4148 ee8bfc92601c6aa6aee882c31ad2b53d19c07a6229bb1ab3e1b63c0e0eff69ce
quota.js 12544 b6a2d197c956bc3857322572f70e4e489120ea6445b34a364955c02a3be209c3
```

## Controller is separate

Use the unchanged controller import closure from immutable `de41506daef3f8f272d89abca7340a069b012142`, not a copy of the four release files. Its local-only receipt validation import does not authorize deploying or invoking a receipt endpoint. Exact committed bytes:

```text
tools/one-shot-caller-journal.mjs 14875 3b889eb08a76c715a00702f9c35409293ca3df6d5996e6f098dff9191eae6ee2
src/admitted.js 1170 56a69862c7f5bd1d19ba96899c5383a94fdb5f38f0b2fdb7a61df3c8a34cf81a
src/index.js 18433 d06151fe5f0519ff0db4c04e98c7603da86ca615eee0f4d1b249f97c3ce82678
src/one-shot.js 4148 ee8bfc92601c6aa6aee882c31ad2b53d19c07a6229bb1ab3e1b63c0e0eff69ce
src/quota.js 13786 21089ad42ac2e1e1ac2977cd657eaafa2ee71afb3e312182649f5745b97f9799
src/receipt-read.js 8971 a9d5c710cce891513c525664c469bd4df9a85016b062945ce69b6b56b9bd93c2
```

## Evidence and remaining gate

- Extracted the exact emitted four modules into a clean, temporary ESM package. Current committed `one-shot.test.mjs`, `index.test.mjs` and `quota.test.js` passed **16/16** there, with mocked AI and temporary SQLite. The pinned separate signed caller passed **6/6** offline. Windows Node 22.16.0 (not a claim of production Node/Workers compatibility); temporary files removed. No real key or reservation.
- GitHub push runs [52939944055](https://github.com/hungdiepcompany-del/VietLawOpen/actions/runs/52939944055) for `de41506` and [52946091444](https://github.com/hungdiepcompany-del/VietLawOpen/actions/runs/52946091444) for `1e4d0d8` completed successfully. Workflow `.github/workflows/ci.yml` covers Rust and static delivery only, not the Worker/caller tests above. No approval or live support follows from a green build.
- The lifetime SQLite singleton and source/prompt uniqueness are unchanged. An earlier valid request might already have consumed the claim; changing ID, rolling back code or waiting for midnight is not a reset. Do not retry, replace the namespace, clear state or bypass this guard. Historical HTTP 503 still has unknown cause and unknown consumption. A future signed-stage response only identifies the current control-flow stage; it is not a validated draft, neuron count or proof of successful inference.
- Both prior trial approvals are exhausted. Any prospective live action requires independent new scope and requalification of the current exact account Free/no-upgrade state, immutable active rollback version and bindings/quota namespace, candidate and controller bytes, model, admission and ephemeral caller custody. Keep ordinary inference and collector off; no automatic operation, deployment or call is authorized by this handoff.
