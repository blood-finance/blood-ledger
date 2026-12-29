# `blood-ledger` — Cross-Language Comparison Harness

Reproducible apples-to-apples benchmarks comparing pre-alpha **Blood `0.0.26` (`-O3`)** against **Rust `1.100.1` (`-C opt-level=3`)** and **Python `3.9.6` (stdlib)** on the exact same machine.

## How to Reproduce

```sh
./bench/compare/run.sh
```

## Measured Results (Apple M4 Max, macOS 27.3)

| Workload | Blood `0.0.26` (`-O3`) | Rust `1.100.1` (`-O3`) | Python `3.9.6` (stdlib) | Honest Takeaway |
| :--- | ---: | ---: | ---: | :--- |
| **WAL v2 100-frame roundtrip** *(encode + 256-entry table IEEE CRC-32 + 16-bit header check + chained decode)* | **59.0 µs** | **52.3 µs** | 208.9 µs *(C `zlib.crc32`)* | Blood is within **1.13x of Rust `-O3`** and **3.5x faster than Python**. |
| **Post 100-transfer double-entry batch** *(fresh ledger + 2 accounts + 100 transfers)* | **9.85 µs** | **5.48 µs** | 20.5 µs | Rust is **1.80x faster** here (native `u128` + leaner minimal baseline without Blood's pending-hold/balancing/flag machinery); Blood is **2.1x faster than Python**. |

## Fairness & Caveats

- Both Blood (`crc32.blood`) and Rust (`ledger_bench.rs`) use the identical 256-entry IEEE 802.3 CRC-32 lookup table and verify every 24-byte header checksum, sequence chain, and frame checksum on decode.
- The Rust & Python baselines implement only the subset of `blood_ledger` checks exercised by `bench_post_batch_100` (they omit two-phase holds, linked chains, and balancing transfers); `blood_ledger` runs the full production code path on every transfer.
- Timings are single-threaded in-memory measurements (zero disk `fsync`) and vary with CPU load and thermal state.
