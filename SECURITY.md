# Security Policy (`blood-ledger`)

> **Pre-Alpha / Unaudited:** `blood-ledger` is experimental and has not undergone an independent security audit.

## Security Scope

High-priority issues for `blood-ledger` include:
- Double-entry conservation violations or `U128` / `WideSum` arithmetic overflow/underflow
- Atomic `LINKED` batch partial-commit or rollback corruption
- Two-phase pending hold double-capture, double-void, or expiry bypass
- WAL v2 frame forgery, silent mid-log truncation, or replay divergence from live ledger state
- Any accidental capability creep out of `caps: []`

## Private Disclosure

Do **not** file public issues for security bugs. Report privately via **GitHub Security Advisories** ("Security" → "Report a vulnerability") with a minimal reproducer or seeded test case.
