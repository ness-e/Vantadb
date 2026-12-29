# VantaDB — Justfile (cross-platform task runner)
# Install: `cargo install just`
# Usage:   `just check` `just test` `just watch` `just verify`
# Shell:   PowerShell on Windows (`just` auto-detects and uses pwsh via
#          `set windows-shell`), POSIX `sh` on macOS/Linux.

# Default shell on non-Windows platforms. Windows uses `windows-shell` below.
set shell := ["sh", "-c"]
# Windows-only override (just picks this over `set shell` on Windows).
set windows-shell := ["pwsh", "-NoProfile", "-Command"]

cargo := "cargo"
nextest_args := "--workspace"

# List available commands
default:
    @just --list

# Check code compiles (fast)
check:
    {{cargo}} check --workspace

# Run clippy lints (deny warnings)
clippy:
    {{cargo}} clippy --workspace --all-targets --all-features -- -D warnings

# Format code (check only) — --all keeps scope aligned with verify.ps1/verify_changed.ps1
fmt:
    {{cargo}} fmt --all -- --check

# Format code (apply fixes)
fmt-fix:
    {{cargo}} fmt

# Run nextest audit profile
test:
    {{cargo}} nextest run --profile audit {{nextest_args}} --build-jobs 2

# Run a specific test
test-one test_name:
    {{cargo}} nextest run --profile audit {{nextest_args}} --test {{test_name}} --build-jobs 2

# Run all tests (slow - includes heavy)
test-all:
    {{cargo}} nextest run --workspace --build-jobs 2

# Run experimental tests
test-experimental:
    {{cargo}} nextest run --profile experimental {{nextest_args}}

# Full pre-flight verification
verify: fmt clippy test deny

# Quick verify (CodeGraph-optimized, ~30s)
verify-quick:
    pwsh -NoProfile -File dev-tools/verify_changed.ps1

# Security audit
deny:
    {{cargo}} deny check

# Audit GitHub Actions workflows (zizmor: high severity + high confidence)
zizmor:
    uvx --from zizmor==1.33.1 zizmor --offline --min-severity high --min-confidence high --format plain .github/workflows .github/actions

# Cargo audit advisories only (use `just audit security` for the unified pipeline)
audit-cargo:
    {{cargo}} audit

# Watch for changes (check + test)
watch:
    {{cargo}} watch -x "check --workspace" -x "nextest run --profile audit {{nextest_args}} --build-jobs 2"

# Watch: check only (fastest)
watch-check:
    {{cargo}} watch -x "check --workspace"

# Unused dependency check
machete:
    {{cargo}} machete

# Feature matrix check (each feature of the core crate in isolation; heavy)
hack:
    cargo hack check -p vantadb --no-default-features --each-feature --no-dev-deps

# Check outdated dependencies
outdated:
    {{cargo}} outdated --exit-code 1

# Binary size analysis
size:
    {{cargo}} bloat --crates

# Clean build artifacts
clean:
    {{cargo}} clean

# Build release
release:
    {{cargo}} build --release

# Run vanta-cli
run-cli:
    {{cargo}} run --features cli

# Run vanta server
run-server:
    {{cargo}} run -p vantadb-server --features server

# Run MCP stdio server (the MCP binary is served by vantadb-server; the
# vantadb-mcp crate is lib-only)
run-mcp:
    {{cargo}} run -p vantadb-server --features server -- --mcp

# Setup Python venv + build SDK
python-setup:
    pwsh -NoProfile -File dev-tools/setup_venv.ps1

# Run Python SDK tests
python-test:
    pwsh -NoProfile -File dev-tools/scripts/validate_python_sdk.ps1

# Type-check Python SDK (mypy config lives in vantadb-python/pyproject.toml)
typecheck:
    cd vantadb-python && uvx --from mypy==2.5.0 mypy

# Generate changelog (manual escape hatch). WARNING: release-plz OWNS CHANGELOG.md
# and does NOT read cliff.toml (release-plz.toml has no `changelog_config`), so this
# overwrites the release-managed file and drops the frontmatter that
# scripts/docs/check-docs.mjs requires. Output goes to a scratch file instead.
changelog:
    git-cliff -o CHANGELOG.generated.md

# Full CI suite (what CI runs)
ci: fmt clippy test deny audit-cargo

# Heavy certification suite (runs locally)
certify:
    pwsh -NoProfile -File dev-tools/nocturnal_suite.ps1

# Unified audit — CLI backend for /audit command Phase 1
# Usage: just audit-quick | audit-ci | audit-lint | audit-security | audit-perf | audit-full
audit-quick:
    pwsh -NoProfile -File dev-tools/audit-all.ps1 -Mode quick
audit-ci:
    pwsh -NoProfile -File dev-tools/audit-all.ps1 -Mode ci
audit-full:
    pwsh -NoProfile -File dev-tools/audit-all.ps1 -Mode full
audit-lint:
    pwsh -NoProfile -File dev-tools/audit-all.ps1 -Mode lint
audit-security:
    pwsh -NoProfile -File dev-tools/audit-all.ps1 -Mode security
audit-perf:
    pwsh -NoProfile -File dev-tools/audit-all.ps1 -Mode perf

# Documentation coverage check
docs:
    pwsh -NoProfile -File scripts/validate-docs-coverage.ps1

# Collect code snapshot for AI context
code-snapshot:
    pwsh -NoProfile -File dev-tools/scripts/collect_code.ps1

# OCR delegation review (advisory, sin API key — Alibaba open-code-review)
ocr:
    pwsh -NoProfile -File dev-tools/ocr-review.ps1

# OCR delegation spec en JSON (para agentes: preview + rules)
ocr-json:
    pwsh -NoProfile -File dev-tools/ocr-review.ps1 -Format json

# Surface check: contract gates for first-run DX (DX-13)
surface-check:
    {{cargo}} nextest run --profile audit -p vantadb --test version_coherence --test sdk_serialization --build-jobs 2
    node scripts/docs/check-npm-versions.mjs

# Regenerate documentation indexes (docs/index.md, llms.txt)
docs-index:
    node scripts/docs/gen-index.mjs --write

# Synchronize all monorepo manifests, surfaces, and doc indexes
sync:
    node scripts/docs/sync-workspace-version.mjs --write
