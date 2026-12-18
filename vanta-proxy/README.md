# vanta-proxy

> **Status: frozen** — not published until 1.0.0 (repository Freeze List). Development resumes after 1.0.0.

LLM wire proxy with memory writeback: forwards `/v1/...` traffic to an
upstream LLM and records selected exchanges into VantaDB.

## Public Rust surface (FIND-458 decision, 2026-12-17)

The crate is `publish = false`, stays out of `default-members` (EXPERIMENTAL,
ADR-031) and no other workspace crate depends on it. Its Rust `pub` items are
therefore intra-workspace, not a versioned contract: the external contract is
the HTTP wire documented in [PROXY.md](../docs/api/PROXY.md) and covered by
`tests/` (wire, protocol-compat fixtures and per-feature suites). Surface size
is measured, never pinned:
`rg --no-filename -o '^\s*pub fn ' vanta-proxy/src | Measure-Object -Line`.
Decision: documented exception - no dedicated boundary-audit wave while the
crate remains unpublished.

## Run

```bash
vanta-proxy [path/to/config.toml]   # default: ./config.toml or $VANTA_PROXY_CONFIG
vanta-proxy --help
```

Copy `config.toml` next to the binary (or point at it), set the upstream API
key inside, and start. Full reference: [PROXY.md](../docs/api/PROXY.md).
