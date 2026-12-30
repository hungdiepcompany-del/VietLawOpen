# P2 search reference + P3 changed-admitted planner
Base 85ba1a69b551a4c9db4c1a838c3a1802360c9314, preserve current first-reader preview immutable. Independent lanes integrated, no real-data change.
- P2 Rust reference with reviewed-version allowlist, Vietnamese normalization, document number/date/issuer and section evidence, current status Unknown. No client UI or search export deployed in this commit.
- P3 offline changed-admitted planner chooses at most one immutable candidate, no transport, no new cron, no AI dispatch, no ledger => Deferred, empty admitted set => no work.
- fmt/Clippy/41 Rust tests and 15 Node tests PASS on exact integration. Planner CLI missing ledger returned Deferred with dispatch:false. No credential, external service or main merge.
