# `blood-ledger` — Agent & Contributor Guide

Pure `caps: []` double-entry accounting kernel with 128-bit amounts, two-phase pending holds, linked atomic batches, and CRC-32 chained WAL v2 recovery (`v0.1.0`, verified on Blood `0.0.28`).

## 1. Fast Orientation
```sh
blood map .                      # Public ledger API map
blood show blood_ledger.Ledger   # Core state & posting methods
```

## 2. File Map
- `u128.blood` — Exact `U128` & 192-bit `WideSum` integer arithmetic (`needs {}`).
- `types.blood` — `Account`, `Transfer`, flags (`PENDING`, `POST_PENDING`, `VOID_PENDING`, `LINKED`, balancing flags), `Error`, `LedgerConservation`.
- `ledger.blood` — `Ledger` state machine (`create_accounts`, `post_transfers`, two-phase holds, linked-chain atomic rollback, `replay_records`, `verify_invariants`).
- `crc32.blood` & `wal.blood` — Chained WAL v2 framing with 256-entry IEEE CRC-32 integrity checks.
- `ledger_tests.blood`, `transfers_tests.blood`, `wal_tests.blood`, `bench_tests.blood` — Tests, fuzzers, and benchmarks.

## 3. Hard Invariants
- **Strict `caps: []` & zero floats:** Zero ambient host capabilities; all balances and sums use exact integer arithmetic.
- **Global conservation:** Total debits == total credits per ledger currency across every committed batch, hold expiration, linked rollback, and WAL replay.
- **Fail closed:** Reject duplicate conflicting IDs, timestamp regressions, cross-ledger transfers, and corrupt WAL frames.
- **Keep `bench_*` in `bench_tests.blood`** and `blood lint` at `0` findings (`{"lexicon": true}`).

## 4. Mandatory Verification Gate
```sh
blood check --all-errors && blood lint
blood test && blood test --release --engine native
blood test --release --guard=underflow && blood test --release --asan
blood test --fuzz 5s
blood-mutants --repo . --diff origin/main --fail-under 90
```
