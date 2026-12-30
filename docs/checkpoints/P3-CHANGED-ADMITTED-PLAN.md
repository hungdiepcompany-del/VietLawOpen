# P3 · changed admissions (offline only)

Baseline: Worker fd440a56c9aed56dfac9ff8f0af53e1837fef1cd. No schedule,
provider dispatch, external source fetch, billing change, or deployment here.
Existing CI is push/PR-only on a public, standard GitHub-hosted runner. The
Worker has an empty immutable allowlist and disabled dispatch. A reader entry
is not admission to third-party inference.

## Implemented
Run `node worker/ops/plan-changed.mjs path/to/ledger.json`. The optional local
ledger is for **dry-run only**; never authorize work from its content. Keys in
the deployed immutable admission map bind exact UTF-8 text, version and anchor
via SHA-256 of JS JSON array encoding. Prompt hashes must match the Worker's
raw prompt. Selection is sorted, at most one unseen pair. Every previous
attempt, including uncertain and failed reservations, suppresses replay.
Missing or invalid receipt records defer. No HTTP client, cron, file writes,
secrets or legal text in output. Fixture:
`{"schema":1,"records":[]}` (an empty fake ledger is not production evidence).
With actual empty admissions this returns Deferred/no-change. Run
`cd worker && npm test` for mock coverage.

## Enablement gates (all remain unproven)
1. Admitted public snapshot must include evidence of source provenance,
   redistribution **and** third-party inference permission reviewed at the
   exact source revision. Pin the model/tokenizer revision and actual count.
   A changed page does not bypass this gate. Withdrawn sources stay excluded.
2. Future runner reads the authoritative durable receipt store, not a file,
   cache, artifact or form. Bind evidence to the approved account, day UTC,
   model and actual provider cutoff. Use a trusted backend with scoped
   Cloudflare credential, configured account and fixed official endpoints.
   Distinguish Workers Free plan, Workers AI entitlement/model availability
   and complete account-wide neuron consumption across all Workers/models.
   The existing admin Bearer validates who sent data, not whether data is true.
   Do not expose it to a caller supplying usage fields, URLs, timestamps, plan
   flags or model IDs. Do not mint a fresh timestamp over stale usage.
3. Cloudflare's official [Billable Usage API](https://developers.cloudflare.com/api/billing/usage/methods/query/)
   supports daily aggregated data, including free usage. This alone does NOT
   demonstrate access, exact neuron units, complete coverage or a provider
   watermark within the Worker's five-minute window. Missing rows/permissions,
   unknown unit, latency, day rollover, omitted pages or sampled data => HOLD.
   [Workers AI pricing](https://developers.cloudflare.com/workers-ai/platform/pricing/)
   documents the shared 10,000/day free allowance, not this account's balance.
   Protect other apps: do not schedule auxiliary work at ≥80% account use.
   A fresh snapshot alone cannot eliminate concurrent usage by other apps;
   no promises of dedicated capacity without account-wide coordination.
4. Only after all evidence exists: use separate internal bearer for a single
   pinned-hash request; keep immutable project cap 1,000 neurons/day, existing
   160 reservation × at most 6 = 960, and existing 9,000 account ceiling.
   Reserve before inference. No retries after a reservation or ambiguous
   response, no fallback providers, no paid upgrade and no auto-publication.
   Draft only; validate every claim and its literal supporting quote/anchor
   against the admitted version before any separate publication decision.
5. GitHub schedule remains **off**. Future candidate 17 minutes past each hour
   on the trusted default branch only, public standard ubuntu-latest runner,
   no elevated/write permissions, five-minute timeout, pinned dependencies,
   single concurrency group, no cancellation of in-flight attempts; no
   artifacts/cache, no PR context/secrets. Explicitly verify repo visibility,
   current billing/limits and runtime evidence first. Scheduled runs may be
   delayed/skipped: durable changed-only selection, never replay missed hours.
   References: [Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions)
   and [schedule behavior](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#schedule).
