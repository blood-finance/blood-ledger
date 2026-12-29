# Contributing to `blood-ledger`

`blood-ledger` is a pure, deterministic, zero-capability (`caps: []`) double-entry accounting kernel.

## Non-Negotiable Invariants

- **`caps: []` stays empty:** Never add `.Fs`, `.Net`, `.Clock`, `.Env`, or `.Process` to `package.blood`.
- **Conservation & monotonicity:** Every transfer must preserve 192-bit `WideSum` double-entry conservation (`debits_posted == credits_posted`, `debits_pending == credits_pending`), reject `timestamp == 0`, and preserve exact idempotent retries.
- **WAL v2 durability:** Any WAL framing change must preserve header CRC-16, chained `seq`/`prev_crc` CRC-32, and distinction between torn tails and mid-log corruption.

## Local Verification

```sh
blood check --all-errors
blood lint
blood test
blood test --release --engine native
blood test --seeds 0:100 --release --engine native
blood test --release --guard=underflow
blood test --release --ubsan
blood test --release --asan
blood test --fuzz 5s
blood-mutants --repo . --diff origin/main --fail-under 90
```

Keep benchmarks in `bench_tests.blood` so downstream `caps: []` consumers resolve cleanly. Contributions are dual-licensed under **`MIT OR Apache-2.0`**.
