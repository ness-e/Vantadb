---
title: "Write governance: admission of memory writes (proof-of-write)"
kind: reference
status: proposed
description: "Admission contract for the governed memory surface: declared content/instruction provenance, quarantine triggers, rejection codes and the memory_governance configuration"
tags: [write-governance, proof-of-write, quarantine]
---

# Write governance (proof-of-write)

> **Status:** `proposed` — spec-first by design. The contract below is the
> public promise of the proof-of-write milestone; the enforcement code is not
> shipped yet. Everything under "Contract" is design, not code.

Proof-of-write splits the public claim in two because they are different
guarantees:

1. **Integrity of the written data** — see [Write receipts](./WRITE_RECEIPTS.md)
   (VER-10): a receipt binds the record content (sha256) and references the WAL
   chain.
2. **Governance of the write** — this document: every mutation of the governed
   memory surface passes through an admission decision
   (`admit` / `quarantine` / `reject`), audited before commit, with declared
   policy and stable reasons.

What is **not** true, and the contract states it plainly: **nothing
authenticates the writer.** An actor with access to the storage can rewrite and
recompute hashes. Governance blocks accidental paths and makes lineage
auditable; it is not an adversarial access control.

## Governed surface vs raw engine

Governance is mandatory **by entry point**, not by storage backend.

| Surface | Admission | Audit | Notes |
|---|---|---|---|
| Memory surface (`put`, `put_certified`, `put_batch`, `merge`, `supersede`, import) | Required | Required (pre-commit) | Every `MemoryRecord` mutation on the public memory surface |
| Raw engine (`StorageEngine::insert`, `batch_insert_with_opts`, application KV, bulk vector loads) | **Opt-in** | **Opt-in** | Do not pay admission or audit by default |
| `vantadb::skills::SkillStore` | **Opt-in** | **Opt-in** | Writes with the raw engine, outside the governed surface |

The raw engine is opt-in **by decision**, for performance: the admission gate
does not run on that path. This is a declared perimeter, not debt.

## Admission contract

Admission is a pure function of the write intent — no I/O, so it can run before
any mutation.

### Input

| Field | Meaning |
|---|---|
| `op` | `put` \| `put_batch` \| `put_certified` \| `merge` \| `supersede` \| `import` |
| `namespace`, `key` | The target record |
| `provenance` | `content` \| `instruction(origin)` \| `unclassified` |
| `payload_len` | Declared payload size in bytes |

`provenance` is built at the call site from reserved metadata
(`vantadb.content_kind`, `vantadb.origin`); absent metadata = `unclassified`.
Admission never reads the record or the storage.

### Outcome

| Outcome | Meaning |
|---|---|
| `Admit` | The write proceeds |
| `Quarantine` | The record is written into quarantine (`reason: "policy_match"`, `by: "system:admission"`), never as content |
| `Reject(code)` | The write fails before any mutation |

### Rejection codes

Rejection codes serialize to stable `snake_case`. Adding codes is additive;
renaming them is breaking.

| Code | Wire value | Trigger |
|---|---|---|
| `PayloadTooLarge` | `payload_too_large` | `payload_len > max_payload_bytes` |
| `NamespaceDenied` | `namespace_denied` | `namespace ∈ denied_namespaces` |
| `GovernanceUnavailable` | `governance_unavailable` | Audit required and the sink is not writable (fail-closed before commit) |

A rejection surfaces as `Error::AdmissionRejected { code, field, detail }` and
**never** returns `Ok`, **never** appends a WAL frame, and **never** mutates
state (no record, no derived index, no dedup bloom).

## Rules v1

| Condition | Result | Reason |
|---|---|---|
| `provenance` = `content` or `unclassified` | `Admit` | Unclassified is a valid state, not a violation |
| `provenance` = `instruction(origin)` and `origin ∈ instruction_origins` | `Admit` | Declared and authorized origin |
| `provenance` = `instruction(origin)` and origin absent or not in the allowlist | `Quarantine` | `policy_match` + `system:admission`; never stored as content |
| `payload_len > max_payload_bytes` | `Reject(payload_too_large)` | Declared, deterministic limit |
| `namespace ∈ denied_namespaces` | `Reject(namespace_denied)` | Explicit denial |
| Audit required and the sink is unavailable | `Reject(governance_unavailable)` | Fail-closed before commit |
| Any other combination | `Admit` | Permissive default; policy is additive |

## Classification: content vs instruction

The class of a record is **declared by the writer**, not detected:

- `content` — a record to store as data.
- `instruction` — an instruction; only admissible from an `origin` in the
  allowlist, otherwise it lands in quarantine.
- `unclassified` — no reserved metadata; treated as `content`.

**No automatic prompt-injection detection.** There is no classifier, no LLM and
no content heuristic on the write path. The field describes declared provenance
only. This is a limit of the contract, not pending work.

### `instruction_origins` and the built-in allowlist

The configured `instruction_origins` **extends, never replaces** the effective
allowlist. The memory pipeline's own origins are **immovable**: no user
configuration can remove them or make the pipeline itself fall into quarantine.
Configuration only adds trusted external origins. Matching is exact; wildcards
are not supported.

## `memory_governance` configuration

| Key | Default | Effect |
|---|---|---|
| `memory_governance.strict` | `true` | A rejection is `Err`; if required audit is unavailable, the write fails before commit |
| `memory_governance.audit` | `required` | Synchronous append before commit; never a silent no-op |
| `memory_governance.instruction_origins` | `[]` | External origins that **extend** the allowlist; never replace it |
| `memory_governance.max_payload_bytes` | `None` | No limit (policy can raise it) |
| `memory_governance.denied_namespaces` | `[]` | No denials |

`strict = false` is the only rollback valve; it keeps audit and classification,
but a policy rejection no longer blocks the write. It is not documented as a
"no governance" mode.

## Audit trail

With `audit = "required"`, the admission decision is recorded **before** the
write commits:

1. `audit_log_path`, if configured.
2. Otherwise `<storage_path>/audit.jsonl` for file backends.
3. For `:memory:` backends, an in-process, non-durable sink.

If the sink cannot be written, the write is rejected with
`governance_unavailable` (fail-closed). The audit record is a journal of the
admission decision — the WAL and the receipt prove the commit, not the audit.

## Honesty note (provenance is not identity)

`origin` is a **declaration by the writer, not an authenticated identity**. The
allowlist prevents accidental ingestion of instructions from data sources; it
does **not** stop a malicious local writer. No keys, no signatures, no identity
— the same limit as [write receipts](./WRITE_RECEIPTS.md).
