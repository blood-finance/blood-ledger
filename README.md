# `blood-ledger`

> **Experimental / Pre-Alpha — Unaudited:** Built on pre-alpha `anomalyco/blood` (`v0.0.26`). Not audited and not intended for production real-money workloads yet.

**`blood-ledger`** is a pure, deterministic, zero-capability (`caps: []`) double-entry accounting kernel written in [Blood](https://github.com/anomalyco/blood).

Inspired by TigerBeetle's accounting model, the entire library compiles with **`caps: []`** in `package.blood` — the Blood compiler proves that nothing in `blood_ledger` can access the network, filesystem, system clock, environment, or OS entropy.

## Why Blood for a Financial Ledger?

In most languages, *"this accounting engine is pure and deterministic"* is a comment you hope nobody accidentally breaks in a PR. In Blood, it is enforced by the manifest and type system:

```blood
Package {
    name: "blood_ledger"
    version: "0.1.0"
    caps: []
}
```

If any function or transitive dependency attempts to touch `.Net`, `.Fs`, `.Clock`, `.Random`, or `.Process`, `blood check` rejects the build.

## Features (`v0.1.0`)

- **Exact 128-bit unsigned arithmetic (`U128`):** Zero IEEE-754 floats; checked overflow/underflow; exact base-10 `std.Show` formatting; combined `posted + pending <= U128_MAX` representability enforcement and 192-bit `WideSum` invariant verification.
- **Strict double-entry conservation:** Every transfer debits one account and credits a distinct account on the same `ledger: u32`, with global + per-account pending attribution verification (`Ledger.verify_invariants()`).
- **Account balance guards & lifecycle:** `ACCOUNT_FLAG_DEBITS_MUST_NOT_EXCEED_CREDITS`, `ACCOUNT_FLAG_CREDITS_MUST_NOT_EXCEED_DEBITS`, `ACCOUNT_FLAG_CLOSED`, and `Ledger.close_account(id, timestamp)`.
- **Atomic linked chains (`LINKED`):** TigerBeetle-style all-or-nothing batches with $O(\text{chain\_len})$ undo-log rollback on failure; standalone `LINKED` calls rejected with `LinkedEventChainOpen`.
- **Two-phase pending holds:** `TRANSFER_FLAG_PENDING`, `TRANSFER_FLAG_POST_PENDING` (with partial capture), `TRANSFER_FLAG_VOID_PENDING`, strict half-open `[timestamp, timestamp + timeout)` expiry, and deterministic `Ledger.expire_pending(now_timestamp)` hold-release sweeps.
- **Balancing transfers:** `TRANSFER_FLAG_BALANCING_DEBIT` / `TRANSFER_FLAG_BALANCING_CREDIT` cap transfer amounts to available balance automatically (rejecting non-zero requests when available balance is zero).
- **Strict monotonicity & exact idempotency:** Rejects `timestamp == 0`; identical retries across standard, capture, void, and capped balancing transfers replay cleanly against stored original requests while conflicting payloads fail with `AccountExistsDiff` / `TransferExistsDiff`.
- **Hardened chained binary WAL codec (`wal.blood`, v2):** Self-framing `BLWL` records with monotonic `seq`, `prev_crc` hash chaining, IEEE 802.3 CRC-32 (`@budget(max_heap_allocs: 0)`), and atomic batch frames (`WAL_KIND_ACCOUNT_BATCH` / `WAL_KIND_TRANSFER_BATCH`) preserving linked chains across crash recovery — distinguishing truncated/zeroed tails from mid-stream length or CRC corruption with zero `.Fs` dependency.

## Install

```sh
blood pkg add github:blood-finance/blood-ledger@v0.1.0 --name blood_ledger
```

## Quick Example

```blood
namespace demo

pub fn run_demo() -> blood_ledger.U128 fails { blood_ledger.Error } {
    let l: blood_ledger.Ledger = blood_ledger.Ledger.new()
    let treasury: blood_ledger.Account = blood_ledger.Account.new(
        blood_ledger.U128.from_u64(1),
        840u32,
        100u16,
        blood_ledger.AccountFlags.none(),
        1,
    )
    let alice: blood_ledger.Account = blood_ledger.Account.new(
        blood_ledger.U128.from_u64(2),
        840u32,
        200u16,
        blood_ledger.AccountFlags.from_bits(blood_ledger.ACCOUNT_FLAG_DEBITS_MUST_NOT_EXCEED_CREDITS),
        2,
    )
    l.create_account(treasury)?
    l.create_account(alice)?

    l.post_transfer(blood_ledger.Transfer.new(
        blood_ledger.U128.from_u64(10),
        blood_ledger.U128.from_u64(1),
        blood_ledger.U128.from_u64(2),
        blood_ledger.U128.from_u64(10_000),
        840u32,
        1u16,
        10,
    ))?

    let _ = l.verify_invariants()?
    let got: blood_ledger.Account = l.get_account(blood_ledger.U128.from_u64(2)) ?? fail blood_ledger.Error.AccountNotFound
    got.available_credit()?
}
```

## Verification & Benchmarks

Measured on Apple Silicon (`macos-arm64`, Blood `0.0.26`, `-O3`, in-memory pure kernel — no disk fsync):

```sh
blood check
blood lint
blood test
blood test --release --engine native
blood test --seeds 0:100 --release --engine native
blood test --release --guard=underflow
blood test --release --ubsan
blood test --release --asan
blood test --fuzz 5s
blood bench --samples 15 --min-ms 150
```

- **Sanitizers & Fuzzing:** Clean under `--guard=underflow`, `--ubsan`, `--asan`, 100/100 seeded native `-O3` oracle sweeps, and `--fuzz 5s` (1,413 edges, 0 failures).
- **Mutation Testing:** Verified with [`jackrdye/blood-mutants`](https://github.com/jackrdye/blood-mutants) at **92.33% raw kill rate (289/313 viable mutants; ~99.3% non-equivalent, 0 unviable)** across 29 focused tests.

| Benchmark | Median | p95 | Peak RSS | Notes |
| :--- | ---: | ---: | ---: | :--- |
| `blood_ledger.bench_post_batch_100` | **7,901 ns/iter** | 8,707 ns/iter | 2.1 MiB | Fresh ledger + 2 accounts + 100 double-entry transfers (~12.6M transfers/sec in-memory) |
| `blood_ledger.bench_two_phase_50` | **9,914 ns/iter** | 10,552 ns/iter | 2.0 MiB | 50 two-phase pending hold + partial capture cycles (100 ops/iter) |
| `blood_ledger.bench_wal_roundtrip_100` | **41,510 ns/iter** | 42,246 ns/iter | 1.9 MiB | Chained `seq`/`prev_crc` encode + IEEE CRC-32 + decode + verify 100 WAL frames (~2.41M frames/sec) |

## Contributing & Security

See [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).

## License

Dual-licensed under **`MIT OR Apache-2.0`** ([LICENSE-MIT](LICENSE-MIT) / [LICENSE-APACHE](LICENSE-APACHE)).
