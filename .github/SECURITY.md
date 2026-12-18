# Security Policy

## Supported Versions

| Version | Supported |
|---------|-----------|
| 0.9.x   | ✅ Supported |
| < 0.9   | ❌ Not maintained |

## Reporting a Vulnerability

Do not open public GitHub issues for security vulnerabilities.

Please report vulnerabilities through:
- **GitHub Security Advisories:** https://github.com/ness-e/Vantadb/security/advisories

Please include reproduction steps, affected components, and potential impact. We will review reports promptly and publish patches with appropriate security advisories.

For incident response and recovery procedures (severity levels, escalation, post-incident review), see the [Disaster Recovery Runbook](../docs/user/operations/DISASTER_RECOVERY_RUNBOOK.md).

## Security Architecture & Scope

- **AES-256-GCM encryption at rest (opt-in)** behind feature `encryption` (not in `default`) with per-artifact envelopes (the **WAL**, **VantaFile** segments, **HNSW** index images, and **backend** key-value store).
- **WAL hash-chain tamper detection** to detect corruption or unauthorized modifications in the write-ahead log.
- **Constant-time token comparison** (`subtle::ConstantTimeEq`) for API key authentication to mitigate timing side channels.
- **Path traversal prevention** on all filesystem operations and database paths.
- **Role-based access control (RBAC) and TLS 1.2+** support on the optional HTTP server (`tls` feature).

For full security practices, threat model, and cryptographic boundaries, refer to [`docs/user/operations/SECURITY.md`](../docs/user/operations/SECURITY.md) and [`docs/user/operations/security/KEY_RUNBOOK.md`](../docs/user/operations/security/KEY_RUNBOOK.md).
