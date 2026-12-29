# `blood-ledger`

> **Experimental / Pre-Alpha — Unaudited:** Built on pre-alpha `anomalyco/blood` (`v0.0.26`). Not audited and not intended for production real-money workloads yet.

**`blood-ledger`** is a pure, deterministic, zero-capability (`caps: []`) double-entry accounting kernel written in [Blood](https://github.com/anomalyco/blood).

Inspired by TigerBeetle's accounting model (unaffiliated), the library declares **`caps: []`** in `package.blood` and uses zero production `needs { ... }` host services — keeping the accounting kernel explicitly isolated from `.Net`, `.Fs`, `.Clock`, `.Env`, and `.Process` host access.

## Verification & Performance Scorecard

| Axis | Verified Status (`Blood 0.0.26 #26b18274`, Apple M4 Max) |
| :--- | :--- |
| **Capability Isolation** | `caps: []` · zero production `needs {}` host services |
| **Checks & Sanitizers** | `blood check --all-errors` · `0` lint · 29/29 VM & `-O3` · `--guard=underflow` · `--asan` *(note: `--ubsan` also passes, instruments C/ObjC only)* |
| **Timed VM Fuzzing** | `blood test --fuzz 5s` — **0 failures** (1,413 edges observed) |
| **Mutation Testing** | [`blood-mutants`](https://github.com/jackrdye/blood-mutants) unfiltered: **92.99%** (292/314 killed, **0 unviable**, 0 timeouts) |
| **Differential Oracle** | **100/100** native `-O3` randomized oracle sweeps with full WAL replay parity |
| **Native `-O3` Speed** | `post_batch_100`: **9.85 µs** (vs. Rust `-O3` 5.48 µs, Python 20.5 µs) · `wal_roundtrip_100`: **59.0 µs** (vs. Rust `-O3` 52.3 µs — **1.13x Rust**, 3.5x faster than Python) — see [bench/compare](bench/compare/README.md) |

## Why Blood for a Financial Ledger?

In most languages, *"this accounting engine takes no ambient I/O"* is a convention you hope nobody accidentally breaks in a PR. In Blood, ambient host capabilities are declared in the manifest:

```blood
Package {
    name: "blood_ledger"
    version: "0.1.0"
    caps: []
}
```

With `caps: []` and zero `needs { ... }` clauses across all production functions, `blood check` rejects accidental use of host services (`.Net`, `.Fs`, `.Clock`, `.Env`, `.Process`) or capability-bearing dependencies *(note: per Blood's package guide, `std.perf.now_ns()` and `dbg` do not require manifest capabilities, and `blood-ledger` uses neither in production code)*.

## Features (`v0.1.0`)

- **Exact 128-bit unsigned arithmetic (`U128`):** Zero IEEE-754 floats; checked overflow/underflow; exact base-10 `std.Show` formatting; combined `posted + pending <= U128_MAX` representability enforcement and 192-bit `WideSum` invariant verification.
- **Strict double-entry conservation:** Every transfer debits one account and credits a distinct account on the same `ledger: u32`, with global + per-account pending attribution verification (`Ledger.verify_invariants()`).
- **Account balance guards & lifecycle:** `ACCOUNT_FLAG_DEBITS_MUST_NOT_EXCEED_CREDITS`, `ACCOUNT_FLAG_CREDITS_MUST_NOT_EXCEED_DEBITS`, `ACCOUNT_FLAG_CLOSED`, and `Ledger.close_account(id, timestamp)`.
- **Atomic linked chains (`LINKED`):** TigerBeetle-style all-or-nothing batches with $O(\text{chain\_len})$ undo-log rollback on failure; standalone `LINKED` calls rejected with `LinkedEventChainOpen`.
- **Two-phase pending holds:** `TRANSFER_FLAG_PENDING`, `TRANSFER_FLAG_POST_PENDING` (with partial capture), `TRANSFER_FLAG_VOID_PENDING`, strict half-open `[timestamp, timestamp + timeout)` expiry when `timeout > 0` (`timeout == 0` holds do not auto-expire), and deterministic `Ledger.expire_pending(now_timestamp)` hold-release sweeps.
- **Balancing transfers:** `TRANSFER_FLAG_BALANCING_DEBIT` / `TRANSFER_FLAG_BALANCING_CREDIT` cap transfer amounts to available balance automatically (rejecting non-zero requests when available balance is zero).
- **Strict monotonicity & semantic idempotency:** Rejects `timestamp == 0`; identical retries across standard, capture, void, and capped balancing transfers replay cleanly against stored original requests (normalizing the `LINKED` flag and ignoring retry timestamps) while conflicting payloads fail with `AccountExistsDiff` / `TransferExistsDiff`.
- **Hardened chained binary WAL codec (`wal.blood`, v2):** Self-framing `BLWL` records with a 24-byte header protected by a **16-bit truncated IEEE CRC-32 header checksum** (`crc32_ieee(hdr_zeroed) & 0xFFFF`), monotonic `seq`, `prev_crc` CRC chaining, and IEEE 802.3 CRC-32 frame checksum (detecting accidental corruption, not cryptographic authentication; a test wrapper in `ledger_tests.blood` verifies zero heap allocations via `@budget(max_heap_allocs: 0)`). Atomic batch frames (`WAL_KIND_ACCOUNT_BATCH` / `WAL_KIND_TRANSFER_BATCH`) preserve linked chains across crash recovery and distinguish truncated or trailing-zero tails from mid-stream length or CRC corruption (a partial non-zero frame followed by zero padding fails recovery rather than silently truncating).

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

Verified on Apple Silicon (`macos-arm64`, Blood `0.0.26` `#26b18274`, in-memory pure kernel — no disk `fsync`; benchmark timings vary with CPU model and machine load):

```sh
blood check --all-errors
blood lint
blood test
blood test --release --engine native
blood test --seeds 0:100 --release --engine native
blood test --release --guard=underflow
blood test --release --asan
blood test --fuzz 5s
blood bench --samples 15 --min-ms 150
```

- **Sanitizers & Fuzzing:** Clean across 29 tests under `--guard=underflow`, `--asan`, 100/100 seeded native `-O3` oracle sweeps, and timed VM `--fuzz 5s` (0 failures).
- **Mutation Testing:** Verified unfiltered with [`jackrdye/blood-mutants`](https://github.com/jackrdye/blood-mutants) (`blood-mutants --repo . --workers 8`) at **92.99% raw kill rate (292/314 viable mutants, 0 unviable, 0 timeouts)** — `wal.blood` **98.95%** (94/95), `types.blood` **100%** (5/5), `ledger.blood` **91.01%** (172/189), `u128.blood` **84.00%** (21/25).

| Benchmark | Sampled Median (`-O3`, quiet M-series) | Peak RSS | Notes |
| :--- | ---: | ---: | :--- |
| `blood_ledger.bench_post_batch_100` | **7,901 ns/iter** | 2.1 MiB | Fresh ledger + 2 accounts + 100 double-entry transfers (~12.7M transfers/sec in-memory) |
| `blood_ledger.bench_two_phase_50` | **9,914 ns/iter** | 2.0 MiB | Fresh ledger + account setup/funding + 50 two-phase pending hold & partial capture cycles |
| `blood_ledger.bench_wal_roundtrip_100` | **41,510 ns/iter** | 1.9 MiB | Chained `seq`/`prev_crc` encode + IEEE CRC-32 + decode + verify 100 WAL frames (~2.41M frames/sec) |

## Contributing & Security

See [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).

## License

Dual-licensed under **`MIT OR Apache-2.0`** ([LICENSE-MIT](LICENSE-MIT) / [LICENSE-APACHE](LICENSE-APACHE)).
