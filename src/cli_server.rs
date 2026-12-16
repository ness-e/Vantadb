//! Backward-compatibility shim for the historical `crate::cli_server` module.
//!
//! REVIEW-10 split the 5327-line god-file into [`crate::server`]:
//! - [`crate::server::state`]    — shared types (`ServerState`, DTOs,
//!   `AuthState` / `AuthIdentity`, `RequestId`, `ConversationTrigger`).
//! - [`crate::server::routing`] — routing, RBAC middleware, telemetry, TLS,
//!   bootstrap and inline tests.
//!
//! Everything that used to live in `crate::cli_server` is re-exported here so
//! existing callers (`vantadb-server`, `tests/request_id.rs`,
//! `tests/rbac_namespace.rs`, `tests/server_auth_rotation.rs`,
//! `vanta-memory/tests/conversation_hook.rs`) keep working without edits.
//!
//! # Status: deliberate shim, NOT deprecated (FIND-687)
//!
//! This module is an identity facade (`pub use crate::server::*;`), not dead
//! surface. It is intentionally **not** marked with the `deprecated` attribute:
//! a module-level marker would emit warnings in every consumer, and those
//! crates build with `-D warnings` (the shim would break them during the
//! window instead of migrating them).
//!
//! **Measured inventory (2026-12-16):** `rg -l 'cli_server' --glob '!target' --glob '!*.md' .`
//! → 29 files. Code-level consumers: `vantadb-server` (`src/main.rs`,
//! `src/server.rs`, `src/scheduler.rs`, `tests/server.rs`,
//! `tests/scheduler_e2e.rs`), `vanta-memory` (`src/services/scheduler.rs`,
//! `src/services/conversation_hook.rs`, `tests/conversation_hook.rs`,
//! `tests/scheduler_loop.rs`), the crate's own `tests/`
//! (`rbac_namespace.rs`, `request_id.rs`, `server_auth_rotation.rs`),
//! `src/cli_handlers/server.rs` and the pin test in
//! `src/server/bootstrap.rs` (asserts `ServerHooks`, `run_with_hooks` and
//! `BackgroundService` resolve through the shim). `vanta-proxy/src/auth.rs`
//! only cites the historical path in a comment. `src/server/routing.rs` is not
//! just a comment: `:58` carries `#[path = "cli_server_auth_tests.rs"]`, so the
//! migration also renames that test file. The 29 also include non-code
//! references the `rg -l` counts: comments in `src/server/{mod,routing}.rs`,
//! `src/metrics/core/registry.rs`, `tests/security.rs`,
//! `tests/security/security_audit.rs`, `tests/api/openapi_yaml_parity.rs`,
//! `vantadb-server/tests/helpers/mod.rs`, plus `scripts/build_routing.ps1`,
//! `.env.tokens.example` and stored review JSONs. The migration cleans them
//! too, and the removal condition below covers all of them.
//!
//! **Migration recipe:** `vantadb::cli_server::X` → `vantadb::server::X`
//! (`X` is the same symbol; [`crate::server`] re-exports it). One crate per
//! change, in this order: `vantadb-server` → `vanta-memory` → `tests/` →
//! comments/docs. No behavior change is expected at any step.
//!
//! **Removal condition:** when `rg -l 'cli_server' --glob '!target' --glob '!*.md' .`
//! returns only this file and the `src/lib.rs` declaration, delete the shim
//! and the declaration together in a `feat!:` wave. Not scheduled yet.

pub use crate::server::*;
