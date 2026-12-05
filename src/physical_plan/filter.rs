//! Physical filter operators: relational conditions and lexical text filters.
//!
//! Split out of the monolithic `physical_plan` module (REVIEW-05).

use crate::error::Result;
use crate::node::UnifiedNode;
use crate::query::PhysicalOperator;

// ─── Physical Filter Operator ────────────────────────────────

/// Physical filter operator that evaluates relational conditions.
pub struct PhysicalFilter<'a> {
    /// Child operator.
    child: Box<dyn PhysicalOperator + 'a>,
    /// Field to filter on.
    field: String,
    /// Comparison operator.
    op: crate::query::RelOp,
    /// Expected value.
    value: crate::node::FieldValue,
}

impl<'a> PhysicalFilter<'a> {
    /// Create a new filter operator wrapping a child operator.
    pub fn new(
        child: Box<dyn PhysicalOperator + 'a>,
        field: String,
        op: crate::query::RelOp,
        value: crate::node::FieldValue,
    ) -> Self {
        Self {
            child,
            field,
            op,
            value,
        }
    }
}

impl PhysicalOperator for PhysicalFilter<'_> {
    fn open(&mut self) -> Result<()> {
        self.child.open()
    }

    fn next(&mut self) -> Result<Option<UnifiedNode>> {
        while let Some(node) = self.child.next()? {
            if evaluate_condition(&node, &self.field, &self.op, &self.value) {
                return Ok(Some(node));
            }
        }
        Ok(None)
    }

    fn close(&mut self) -> Result<()> {
        self.child.close()
    }
}

/// Compare a stored value against the query's expected value.
///
/// **SQL three-valued logic (FIND-568):** a `Null` operand — on **either**
/// side — makes the comparison UNKNOWN, so the row is discarded for **every**
/// operator (including `Eq` and `Neq`). A type mismatch is also a non-match:
/// the engine never coerces (exact `Int`↔`Float` ordering is the one exception,
/// FIND-157). The same predicate backs the JOIN `ON` comparison so both paths
/// answer identically.
pub(crate) fn compare_values(
    actual: &crate::node::FieldValue,
    expected: &crate::node::FieldValue,
    op: &crate::query::RelOp,
) -> bool {
    use crate::node::FieldValue;
    use crate::query::RelOp;
    match (actual, expected) {
        // FIND-568: NULL is never equal, not even to NULL.
        (FieldValue::Null, _) | (_, FieldValue::Null) => false,
        (FieldValue::String(a), FieldValue::String(e)) => match op {
            RelOp::Eq => a == e,
            RelOp::Neq => a != e,
            RelOp::Gt => a > e,
            RelOp::Gte => a >= e,
            RelOp::Lt => a < e,
            RelOp::Lte => a <= e,
        },
        (FieldValue::Int(a), FieldValue::Int(e)) => match op {
            RelOp::Eq => a == e,
            RelOp::Neq => a != e,
            RelOp::Gt => a > e,
            RelOp::Gte => a >= e,
            RelOp::Lt => a < e,
            RelOp::Lte => a <= e,
        },
        (FieldValue::Float(a), FieldValue::Float(e)) => match op {
            RelOp::Eq => a == e,
            RelOp::Neq => a != e,
            RelOp::Gt => a > e,
            RelOp::Gte => a >= e,
            RelOp::Lt => a < e,
            RelOp::Lte => a <= e,
        },
        (FieldValue::Bool(a), FieldValue::Bool(e)) => match op {
            RelOp::Eq => a == e,
            RelOp::Neq => a != e,
            _ => false,
        },
        // FIND-157: both variants are numeric — compare in the real
        // domain via the exact `i64`↔`f64` ordering (no `as f64`
        // precision loss above 2^53). `None` (non-finite float) ⇒
        // false for every operator, including `Neq`.
        (FieldValue::Int(a), FieldValue::Float(e)) => super::cmp_int_float(*a, *e)
            .map(|ord| super::rel_op_matches(ord, op))
            .unwrap_or(false),
        (FieldValue::Float(a), FieldValue::Int(e)) => super::cmp_int_float(*e, *a)
            .map(|ord| super::rel_op_matches(ord.reverse(), op))
            .unwrap_or(false),
        _ => false,
    }
}

pub(crate) fn evaluate_condition(
    node: &UnifiedNode,
    field: &str,
    op: &crate::query::RelOp,
    expected: &crate::node::FieldValue,
) -> bool {
    // FIND-556: parser-produced field refs may carry the table alias
    // (`p.name`) while stored keys never do — exact key first (a real
    // dotted key like `meta.env` wins), then the stripped form. The JOIN
    // and subquery paths already stripped unconditionally.
    let actual = node
        .relational
        .get(field)
        .or_else(|| node.relational.get(super::strip_alias(field)));

    // FIND-568: a missing field is the same "no value" case as an explicit
    // NULL — the row is discarded for every operator, `Neq` included.
    match actual {
        Some(actual) => compare_values(actual, expected, op),
        None => false,
    }
}

// ─── Physical Text Filter Operator ────────────────────────────

/// Physical text filter operator that evaluates lexical text conditions
/// (phrase-aware) against a node's string field.
pub struct PhysicalTextFilter<'a> {
    /// Child operator.
    child: Box<dyn PhysicalOperator + 'a>,
    /// Field to filter on.
    field: String,
    /// Text query (quoted phrases preserved).
    query: String,
}

impl<'a> PhysicalTextFilter<'a> {
    /// Create a new text filter operator wrapping a child operator.
    pub fn new(child: Box<dyn PhysicalOperator + 'a>, field: String, query: String) -> Self {
        Self {
            child,
            field,
            query,
        }
    }
}

impl PhysicalOperator for PhysicalTextFilter<'_> {
    fn open(&mut self) -> Result<()> {
        self.child.open()
    }

    fn next(&mut self) -> Result<Option<UnifiedNode>> {
        while let Some(node) = self.child.next()? {
            if let Some(crate::node::FieldValue::String(value)) = node.relational.get(&self.field) {
                if crate::text_index::text_contains_query(value, &self.query) {
                    return Ok(Some(node));
                }
            }
        }
        Ok(None)
    }

    fn close(&mut self) -> Result<()> {
        self.child.close()
    }
}
