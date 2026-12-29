#!/usr/bin/env python3
"""Idiomatic Python stdlib baseline matching blood_ledger.bench_post_batch_100 & bench_wal_roundtrip_100."""

import statistics
import struct
import time
import zlib


def run_post_batch_100() -> int:
    accounts = {1: [1, 0, 0], 2: [1, 0, 0]}
    transfers = {}
    last_ts = 2
    for i in range(100):
        tid = i + 10
        assert tid > last_ts
        d = accounts[1]
        c = accounts[2]
        assert d[0] == 1 and c[0] == 1
        d[1] += 500
        c[2] += 500
        transfers[tid] = (1, 2, 500, 1, 1)
        last_ts = tid
    return len(transfers)


def run_wal_roundtrip_100() -> int:
    buf = bytearray()
    prev_crc = 0
    for i in range(100):
        seq = i + 1
        start = len(buf)
        hdr = bytearray(struct.pack("<4sBBHIQI", b"BLWL", 2, 2, 0, 104, seq, prev_crc))
        hcrc = zlib.crc32(hdr) & 0xFFFF
        struct.pack_into("<H", hdr, 6, hcrc)
        buf.extend(hdr)
        buf.extend(struct.pack("<QQQQQQQQQQIHHQQ", seq, 0, 1, 0, 2, 0, 1000 + i, 0, 0, 0, 1, 1, 0, 0, seq))
        fcrc = zlib.crc32(memoryview(buf)[start:]) & 0xFFFFFFFF
        buf.extend(struct.pack("<I", fcrc))
        prev_crc = fcrc

    pos = 0
    expected_seq = 1
    expected_prev = 0
    count = 0
    mv = memoryview(buf)
    while pos < len(buf):
        hdr = bytearray(mv[pos : pos + 24])
        assert hdr[0:4] == b"BLWL"
        got_hcrc = struct.unpack_from("<H", hdr, 6)[0]
        hdr[6] = 0
        hdr[7] = 0
        assert (zlib.crc32(hdr) & 0xFFFF) == got_hcrc
        plen, seq, prev = struct.unpack_from("<IQI", hdr, 8)
        assert seq == expected_seq and prev == expected_prev
        body_end = pos + 24 + plen
        got_crc = struct.unpack_from("<I", mv, body_end)[0]
        assert (zlib.crc32(mv[pos:body_end]) & 0xFFFFFFFF) == got_crc
        expected_seq += 1
        expected_prev = got_crc
        pos = body_end + 4
        count += 1
    return count


def bench(name: str, iters: int, samples: int, fn) -> None:
    for _ in range(20):
        fn()
    vals = []
    for _ in range(samples):
        t0 = time.perf_counter_ns()
        for _ in range(iters):
            fn()
        vals.append((time.perf_counter_ns() - t0) / iters)
    print(f"{name}: median={statistics.median(vals):.1f} ns/iter")


if __name__ == "__main__":
    bench("python_post_batch_100", 500, 15, run_post_batch_100)
    bench("python_wal_roundtrip_100", 200, 15, run_wal_roundtrip_100)
