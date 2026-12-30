//! Write-admission policy for the memory surface (proof-of-write).
//!
//! A pure, deterministic, I/O-free decision over a [`crate::admission::WriteIntent`]: a write is
//! either **admitted**, **quarantined** (written, but held for review), or
//! **rejected** (not written at all). The policy is evaluated *before* any
//! mutation, embedding, or purge, and it never reads the store.
//!
//! [`crate::admission::evaluate`] takes the intent plus an [`crate::admission::AdmissionPolicy`] and returns an
//! [`crate::admission::Admission`] verdict. The governed write surface (`put`, `put_batch`,
//! `merge`, `supersede`, `import`) translates that verdict into a mutation, a
//! quarantine, or an `Error::AdmissionRejected`.
//!
//! # Honest limits (deliberate, not pending work)
//!
//! - **Provenance is a declaration, not an identity.** [`crate::admission::Provenance`] is what
//!   the writer claims; nothing here authenticates who wrote it. The allowlist
//!   blocks *accidental* ingestion of instructions from data sources; it does
//!   not stop a local, malicious writer.
//! - **No automatic prompt-injection detection.** There is no classifier, no
//!   model, no content heuristic in the write path. The policy is a pure
//!   function of declared metadata.

use std::fmt;

/// Built-in instruction origins for the memory pipeline.
///
/// These are **immutable**: no user configuration can remove them or make the
/// pipeline's own writers fall into quarantine. [`AdmissionPolicy::instruction_origins`]
/// only *extends* this allowlist; it never replaces it.
pub const BUILTIN_INSTRUCTION_ORIGINS: [&str; 5] = [
    "vanta-memory:capture",
    "vanta-memory:dream",
    "vanta-memory:persona",
    "vanta-memory:skills",
    "vanta-memory:seed",
];

/// Quarantine reason stamped when an `instruction` declares an unauthorized
/// (or absent) origin.
pub const QUARANTINE_REASON_POLICY_MATCH: &str = "policy_match";

/// Quarantine actor for admission-triggered quarantines.
pub const QUARANTINE_ACTOR_ADMISSION: &str = "system:admission";

/// Reserved metadata key: the writer-declared content class (`content` |
/// `instruction` | `unclassified`). Absence = `unclassified`. T3 reads it
/// directly from `MemoryMetadata`; T6's typed accessors
/// (`MemoryRecord::content_kind()` / `origin()`) **must reuse these
/// constants** rather than redeclaring the literal.
pub const CONTENT_KIND_KEY: &str = "vantadb.content_kind";

/// Reserved metadata key: an instruction's declared origin (optional string).
/// Only meaningful when [`CONTENT_KIND_KEY`] is `instruction`.
pub const ORIGIN_KEY: &str = "vantadb.origin";

/// The mutation being admitted. Mirrors the governed write surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOp {
    /// Single-record insert or update.
    Put,
    /// All-or-nothing batch insert.
    PutBatch,
    /// Single insert that also emits an integrity receipt.
    PutCertified,
    /// Record merge.
    Merge,
    /// Lifecycle supersede.
    Supersede,
    /// External data import.
    Import,
}

/// Writer-declared provenance of a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance<'a> {
    /// Plain content.
    Content,
    /// An instruction, optionally naming its origin. `None` means the origin
    /// was not declared — a valid state that falls into quarantine, never
    /// content.
    Instruction { origin: Option<&'a str> },
    /// No provenance metadata present. A valid state, not a violation.
    Unclassified,
}

/// The input to the pure admission decision.
#[derive(Debug, Clone, Copy)]
pub struct WriteIntent<'a> {
    /// The mutation kind. Carried for the call site (audit/error context);
    /// the v1 rules do not branch on it.
    pub op: WriteOp,
    /// Target namespace.
    pub namespace: &'a str,
    /// Target key. Carried for the call site; the v1 rules do not branch on it.
    pub key: &'a str,
    /// Writer-declared provenance.
    pub provenance: Provenance<'a>,
    /// Serialized payload length in bytes.
    pub payload_len: usize,
}

/// Deterministic admission policy. Owned so it is cheap to clone and thread;
/// [`crate::admission::evaluate`] borrows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmissionPolicy {
    /// External instruction origins that **extend** the immutable
    /// [`BUILTIN_INSTRUCTION_ORIGINS`]. Empty by default — the built-ins alone
    /// still authorize the pipeline.
    pub instruction_origins: Vec<String>,
    /// Hard payload ceiling in bytes. `None` = no limit.
    pub max_payload_bytes: Option<usize>,
    /// Namespaces explicitly denied. Empty by default.
    pub denied_namespaces: Vec<String>,
    /// When `true` and [`Self::audit_available`] is `false`, the write is
    /// rejected with `GovernanceUnavailable` (fail-closed before commit).
    pub audit_required: bool,
    /// Whether the audit sink is currently writable. The call site supplies
    /// this at runtime; the pure evaluator just reads it.
    pub audit_available: bool,
}

impl Default for AdmissionPolicy {
    /// The zero policy: no restrictions, admits everything (D3 — the policy is
    /// additive). The fail-closed `strict`/`audit` defaults live in
    /// `Config::memory_governance`; the call site sets [`Self::audit_required`]
    /// explicitly from that configuration.
    fn default() -> Self {
        Self {
            instruction_origins: Vec::new(),
            max_payload_bytes: None,
            denied_namespaces: Vec::new(),
            audit_required: false,
            audit_available: true,
        }
    }
}

/// A stable, machine-readable rejection code.
///
/// The wire form is `snake_case` (`payload_too_large`, `namespace_denied`,
/// `governance_unavailable`). Adding a code is additive; renaming one is a
/// breaking change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectionCode {
    /// Payload exceeds the declared `max_payload_bytes`.
    PayloadTooLarge,
    /// The namespace is explicitly denied.
    NamespaceDenied,
    /// Audit is required but the sink is unavailable (fail-closed).
    GovernanceUnavailable,
}

impl RejectionCode {
    /// The stable `snake_case` string form of this code.
    pub fn as_str(self) -> &'static str {
        match self {
            RejectionCode::PayloadTooLarge => "payload_too_large",
            RejectionCode::NamespaceDenied => "namespace_denied",
            RejectionCode::GovernanceUnavailable => "governance_unavailable",
        }
    }
}

impl fmt::Display for RejectionCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The reason a write was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmissionRejection {
    /// Stable machine-readable code.
    pub code: RejectionCode,
    /// The offending field, when there is one (`payload_len`, `namespace`).
    pub field: Option<&'static str>,
    /// Human-readable detail for the operator.
    pub detail: String,
}

/// The verdict of the pure admission decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admission {
    /// Write proceeds.
    Admit,
    /// Write is persisted into quarantine, not discarded. `reason` is a
    /// reserved quarantine reason; `by` names the actor that stamped it.
    Quarantine {
        /// Reserved reason code.
        reason: &'static str,
        /// Actor (`system:admission`).
        by: &'static str,
    },
    /// Write is refused outright; nothing is persisted.
    Reject(AdmissionRejection),
}

/// True when `origin` is authorized: a built-in, or an externally-configured
/// origin. Exact match, no wildcards.
pub fn origin_is_authorized(origin: &str, configured: &[String]) -> bool {
    BUILTIN_INSTRUCTION_ORIGINS.contains(&origin) || configured.iter().any(|o| o.as_str() == origin)
}

/// The pure admission decision over `intent` under `policy`.
///
/// Deterministic and side-effect free: the same `(intent, policy)` always
/// yields the same [`crate::admission::Admission`]. Hard refusals (payload limit, denied
/// namespace, unavailable audit) are checked before the quarantine decision,
/// because a `Reject` persists nothing while a `Quarantine` does.
pub fn evaluate(intent: &WriteIntent<'_>, policy: &AdmissionPolicy) -> Admission {
    if let Some(max) = policy.max_payload_bytes {
        if intent.payload_len > max {
            return Admission::Reject(AdmissionRejection {
                code: RejectionCode::PayloadTooLarge,
                field: Some("payload_len"),
                detail: format!("payload {} bytes exceeds limit {max}", intent.payload_len),
            });
        }
    }

    if policy
        .denied_namespaces
        .iter()
        .any(|ns| ns.as_str() == intent.namespace)
    {
        return Admission::Reject(AdmissionRejection {
            code: RejectionCode::NamespaceDenied,
            field: Some("namespace"),
            detail: format!("namespace {} is denied", intent.namespace),
        });
    }

    if policy.audit_required && !policy.audit_available {
        return Admission::Reject(AdmissionRejection {
            code: RejectionCode::GovernanceUnavailable,
            field: None,
            detail: "audit sink unavailable and audit is required".to_string(),
        });
    }

    match intent.provenance {
        Provenance::Content | Provenance::Unclassified => Admission::Admit,
        Provenance::Instruction { origin } => match origin {
            Some(o) if origin_is_authorized(o, &policy.instruction_origins) => Admission::Admit,
            _ => Admission::Quarantine {
                reason: QUARANTINE_REASON_POLICY_MATCH,
                by: QUARANTINE_ACTOR_ADMISSION,
            },
        },
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;

    fn intent(provenance: Provenance<'static>) -> WriteIntent<'static> {
        WriteIntent {
            op: WriteOp::Put,
            namespace: "docs",
            key: "k1",
            provenance,
            payload_len: 10,
        }
    }

    // ── §3.2 rule table, one test per row ─────────────────────

    #[test]
    fn content_provenance_is_admitted() {
        let i = intent(Provenance::Content);
        assert_eq!(evaluate(&i, &AdmissionPolicy::default()), Admission::Admit);
    }

    #[test]
    fn unclassified_provenance_is_admitted() {
        let i = intent(Provenance::Unclassified);
        assert_eq!(evaluate(&i, &AdmissionPolicy::default()), Admission::Admit);
    }

    #[test]
    fn instruction_with_configured_origin_is_admitted() {
        let p = AdmissionPolicy {
            instruction_origins: vec!["trusted:web".to_string()],
            ..AdmissionPolicy::default()
        };
        let i = intent(Provenance::Instruction {
            origin: Some("trusted:web"),
        });
        assert_eq!(evaluate(&i, &p), Admission::Admit);
    }

    #[test]
    fn instruction_with_builtin_origin_is_admitted() {
        for origin in BUILTIN_INSTRUCTION_ORIGINS {
            let i = intent(Provenance::Instruction {
                origin: Some(origin),
            });
            assert_eq!(
                evaluate(&i, &AdmissionPolicy::default()),
                Admission::Admit,
                "built-in origin {origin} must be authorized"
            );
        }
    }

    #[test]
    fn instruction_with_unknown_origin_is_quarantined() {
        let i = intent(Provenance::Instruction {
            origin: Some("untrusted:web"),
        });
        assert_eq!(
            evaluate(&i, &AdmissionPolicy::default()),
            Admission::Quarantine {
                reason: QUARANTINE_REASON_POLICY_MATCH,
                by: QUARANTINE_ACTOR_ADMISSION,
            }
        );
    }

    #[test]
    fn instruction_without_origin_is_quarantined() {
        let i = intent(Provenance::Instruction { origin: None });
        assert_eq!(
            evaluate(&i, &AdmissionPolicy::default()),
            Admission::Quarantine {
                reason: QUARANTINE_REASON_POLICY_MATCH,
                by: QUARANTINE_ACTOR_ADMISSION,
            }
        );
    }

    #[test]
    fn payload_over_limit_is_rejected() {
        let p = AdmissionPolicy {
            max_payload_bytes: Some(5),
            ..AdmissionPolicy::default()
        };
        let i = WriteIntent {
            payload_len: 10,
            ..intent(Provenance::Content)
        };
        match evaluate(&i, &p) {
            Admission::Reject(r) => assert_eq!(r.code, RejectionCode::PayloadTooLarge),
            other => panic!("expected Reject, got {other:?}"),
        }
    }

    #[test]
    fn payload_at_limit_is_admitted() {
        let p = AdmissionPolicy {
            max_payload_bytes: Some(10),
            ..AdmissionPolicy::default()
        };
        let i = WriteIntent {
            payload_len: 10,
            ..intent(Provenance::Content)
        };
        assert_eq!(evaluate(&i, &p), Admission::Admit);
    }

    #[test]
    fn denied_namespace_is_rejected() {
        let p = AdmissionPolicy {
            denied_namespaces: vec!["docs".to_string()],
            ..AdmissionPolicy::default()
        };
        let i = intent(Provenance::Content);
        match evaluate(&i, &p) {
            Admission::Reject(r) => assert_eq!(r.code, RejectionCode::NamespaceDenied),
            other => panic!("expected Reject, got {other:?}"),
        }
    }

    #[test]
    fn audit_required_but_unavailable_is_rejected() {
        let p = AdmissionPolicy {
            audit_required: true,
            audit_available: false,
            ..AdmissionPolicy::default()
        };
        let i = intent(Provenance::Content);
        match evaluate(&i, &p) {
            Admission::Reject(r) => assert_eq!(r.code, RejectionCode::GovernanceUnavailable),
            other => panic!("expected Reject, got {other:?}"),
        }
    }

    #[test]
    fn audit_required_and_available_is_admitted() {
        let p = AdmissionPolicy {
            audit_required: true,
            ..AdmissionPolicy::default()
        };
        let i = intent(Provenance::Content);
        assert_eq!(evaluate(&i, &p), Admission::Admit);
    }

    // ── IA-5: determinism ─────────────────────────────────────

    #[test]
    fn evaluate_is_deterministic() {
        let p = AdmissionPolicy::default();
        let cases = [
            intent(Provenance::Content),
            intent(Provenance::Unclassified),
            intent(Provenance::Instruction {
                origin: Some("vanta-memory:skills"),
            }),
            intent(Provenance::Instruction {
                origin: Some("nope"),
            }),
        ];
        for c in cases {
            let a = evaluate(&c, &p);
            let b = evaluate(&c, &p);
            assert_eq!(a, b, "evaluate is not deterministic for {c:?}");
        }
    }

    // ── §4.2: built-ins are immutable ─────────────────────────

    #[test]
    fn empty_instruction_origins_do_not_quarantine_the_pipeline() {
        // Default config declares no instruction origins; the built-ins still
        // authorize the pipeline's own writers (§4.2 — an override cannot
        // quarantine the pipeline).
        let p = AdmissionPolicy::default();
        for origin in ["vanta-memory:skills", "vanta-memory:seed"] {
            let i = intent(Provenance::Instruction {
                origin: Some(origin),
            });
            assert_eq!(
                evaluate(&i, &p),
                Admission::Admit,
                "an override must not quarantine built-in origin {origin}"
            );
        }
    }

    // ── RejectionCode contract ────────────────────────────────

    #[test]
    fn rejection_code_serializes_to_stable_snake_case() {
        assert_eq!(RejectionCode::PayloadTooLarge.as_str(), "payload_too_large");
        assert_eq!(RejectionCode::NamespaceDenied.as_str(), "namespace_denied");
        assert_eq!(
            RejectionCode::GovernanceUnavailable.as_str(),
            "governance_unavailable"
        );
        assert_eq!(
            RejectionCode::PayloadTooLarge.to_string(),
            "payload_too_large"
        );
        assert_eq!(
            serde_json::to_string(&RejectionCode::PayloadTooLarge).unwrap(),
            "\"payload_too_large\""
        );
    }

    #[test]
    fn reject_is_a_hard_refusal_not_a_quarantine() {
        let p = AdmissionPolicy {
            max_payload_bytes: Some(0),
            ..AdmissionPolicy::default()
        };
        let i = WriteIntent {
            payload_len: 1,
            ..intent(Provenance::Content)
        };
        assert!(matches!(evaluate(&i, &p), Admission::Reject(_)));
    }
}
