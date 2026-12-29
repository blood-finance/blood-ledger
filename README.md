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

- **Exact 128-bit unsigned arithmetic (`U128`):** Zero IEEE-754 floats; checked overflow/underflow; exact base-10 `std.Show` formatting.
- **Strict double-entry conservation:** Every transfer debits one account and credits a distinct account on the same `ledger: u32`, with global invariant verification (`Ledger.verify_invariants()`).
- **Account balance guards:** `ACCOUNT_FLAG_DEBITS_MUST_NOT_EXCEED_CREDITS`, `ACCOUNT_FLAG_CREDITS_MUST_NOT_EXCEED_DEBITS`, and `ACCOUNT_FLAG_CLOSED`.
- **Atomic linked chains (`LINKED`):** TigerBeetle-style all-or-nothing batches with $O(\text{chain\_len})$ undo-log rollback on failure.
- **Two-phase pending holds:** `TRANSFER_FLAG_PENDING`, `TRANSFER_FLAG_POST_PENDING` (with partial capture), `TRANSFER_FLAG_VOID_PENDING`, and deterministic caller-supplied timeout expiry.
- **Balancing transfers:** `TRANSFER_FLAG_BALANCING_DEBIT` / `TRANSFER_FLAG_BALANCING_CREDIT` cap transfer amounts to available balance automatically.
- **Idempotency:** Identical duplicate accounts/transfers replay cleanly; conflicting payloads fail with `AccountExistsDiff` / `TransferExistsDiff`.
- **Pure binary WAL frame codec (`wal.blood`):** Self-framing `BLWL` records with IEEE 802.3 CRC-32 (`crc32_ieee`, verified against `zlib.crc32` with `@budget(max_heap_allocs: 0)`), distinguishing crash torn-tail writes from mid-stream bit-flip corruption — zero `.Fs` dependency, ready to be wrapped by durable storage servers such as [`tigerblood`](https://github.com/blood-finance/tigerblood).

## Install

```sh
blood pkg add github:blood-finance/blood-ledger@v0.1.0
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
blood test --seeds 0:100
blood bench --samples 15 --min-ms 150
```

| Benchmark | Median | p95 | Peak RSS | Notes |
| :--- | ---: | ---: | ---: | :--- |
| `blood_ledger.bench_post_batch_100` | **6,036 ns/iter** | 6,066 ns/iter | 2.0 MiB | Fresh ledger + 2 accounts + 100 double-entry transfers (~16.5M transfers/sec in-memory) |
| `blood_ledger.bench_two_phase_50` | **7,918 ns/iter** | 7,987 ns/iter | 2.0 MiB | 50 two-phase pending hold + partial capture cycles (100 ops/iter) |
| `blood_ledger.bench_wal_roundtrip_100` | **35,192 ns/iter** | 35,645 ns/iter | 1.9 MiB | Encode + IEEE CRC-32 + decode + CRC-32 verify 100 WAL frames (~2.84M frames/sec) |

## License

Dual-licensed under **`MIT OR Apache-2.0`** ([LICENSE-MIT](LICENSE-MIT) / [LICENSE-APACHE](LICENSE-APACHE)).
