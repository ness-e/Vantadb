# vanta-proxy

> **Status: active (experimental, v0.10.0 publish prep)** — per owner decision A4 (2026-12-26), `vanta-proxy` is prepared for `v0.10.0` publication on crates.io (currently held by `release = false` in `release-plz.toml` until the owner's first token-based publish bootstraps Trusted Publishing).

LLM wire proxy with memory writeback: forwards `/v1/...` traffic to an
upstream LLM and records selected exchanges into VantaDB.

## Public Rust surface (DIST-18, 2026-12-27)

The manifest is publishable (`0.10.0`) and stays out of `default-members`
(EXPERIMENTAL, ADR-031) so it does not block Fast Gate. Its primary external
contract is the HTTP wire documented in [PROXY.md](../docs/api/PROXY.md) and
covered by `tests/` (wire, protocol-compat fixtures and per-feature suites).
Surface size is measured, never pinned:
`rg --no-filename -o '^\s*pub fn ' vanta-proxy/src | Measure-Object -Line`.

## Run

```bash
vanta-proxy [path/to/config.toml]   # default: ./config.toml or $VANTA_PROXY_CONFIG
vanta-proxy --help
```

Copy `config.toml` next to the binary (or point at it), set the upstream API
key inside, and start. Full reference: [PROXY.md](../docs/api/PROXY.md).
