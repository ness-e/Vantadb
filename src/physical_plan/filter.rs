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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;
    use crate::node::FieldValue;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    struct VecOperator {
        nodes: std::vec::IntoIter<UnifiedNode>,
        opened: Arc<AtomicBool>,
        closed: Arc<AtomicBool>,
        fail_on: Option<&'static str>,
    }

    impl VecOperator {
        fn from_nodes(nodes: Vec<UnifiedNode>) -> Self {
            Self {
                nodes: nodes.into_iter(),
                opened: Arc::new(AtomicBool::new(false)),
                closed: Arc::new(AtomicBool::new(false)),
                fail_on: None,
            }
        }

        fn with_flags(
            nodes: Vec<UnifiedNode>,
            opened: Arc<AtomicBool>,
            closed: Arc<AtomicBool>,
        ) -> Self {
            Self {
                nodes: nodes.into_iter(),
                opened,
                closed,
                fail_on: None,
            }
        }

        fn failing(stage: &'static str) -> Self {
            Self {
                nodes: Vec::new().into_iter(),
                opened: Arc::new(AtomicBool::new(false)),
                closed: Arc::new(AtomicBool::new(false)),
                fail_on: Some(stage),
            }
        }
    }

    impl PhysicalOperator for VecOperator {
        fn open(&mut self) -> Result<()> {
            if self.fail_on == Some("open") {
                return Err(Error::Iql(crate::error::ChainedError::msg("open failed")));
            }
            self.opened.store(true, Ordering::SeqCst);
            Ok(())
        }

        fn next(&mut self) -> Result<Option<UnifiedNode>> {
            if self.fail_on == Some("next") {
                return Err(Error::Iql(crate::error::ChainedError::msg("next failed")));
            }
            Ok(self.nodes.next())
        }

        fn close(&mut self) -> Result<()> {
            if self.fail_on == Some("close") {
                return Err(Error::Iql(crate::error::ChainedError::msg("close failed")));
            }
            self.closed.store(true, Ordering::SeqCst);
            Ok(())
        }
    }

    fn node_with_field(id: u128, field: &str, value: FieldValue) -> UnifiedNode {
        let mut node = UnifiedNode::new(id);
        node.relational.insert(field.to_string(), value);
        node
    }

    fn collect_ids(mut op: impl PhysicalOperator) -> Vec<u128> {
        op.open().expect("open");
        let mut ids = Vec::new();
        while let Some(node) = op.next().expect("next") {
            ids.push(node.id);
        }
        op.close().expect("close");
        ids
    }

    #[test]
    fn text_filter_exact_term_match_and_non_match() {
        let nodes = vec![
            node_with_field(1, "bio", FieldValue::String("rust systems engineer".into())),
            node_with_field(2, "bio", FieldValue::String("python data analyst".into())),
            node_with_field(3, "bio", FieldValue::String("rustacean".into())),
        ];
        let filter = PhysicalTextFilter::new(
            Box::new(VecOperator::from_nodes(nodes)),
            "bio".into(),
            "rust".into(),
        );
        // Whitespace tokenization matches exact tokens, not substrings.
        assert_eq!(collect_ids(filter), vec![1]);
    }

    #[test]
    fn text_filter_is_case_insensitive_ascii_and_unicode() {
        let nodes = vec![
            node_with_field(1, "bio", FieldValue::String("Rust Systems".into())),
            node_with_field(2, "bio", FieldValue::String("ÁRBOL verde".into())),
            node_with_field(3, "bio", FieldValue::String("unrelated".into())),
        ];
        let filter_ascii = PhysicalTextFilter::new(
            Box::new(VecOperator::from_nodes(nodes.clone())),
            "bio".into(),
            "RUST systems".into(),
        );
        assert_eq!(collect_ids(filter_ascii), vec![1]);

        let filter_unicode = PhysicalTextFilter::new(
            Box::new(VecOperator::from_nodes(nodes)),
            "bio".into(),
            "árbol VERDE".into(),
        );
        assert_eq!(collect_ids(filter_unicode), vec![2]);
    }

    #[test]
    fn text_filter_enforces_strict_phrase_adjacency() {
        let nodes = vec![
            node_with_field(1, "text", FieldValue::String("alpha beta gamma".into())),
            node_with_field(2, "text", FieldValue::String("beta alpha gamma".into())),
            node_with_field(3, "text", FieldValue::String("alpha x beta gamma".into())),
        ];
        let filter = PhysicalTextFilter::new(
            Box::new(VecOperator::from_nodes(nodes)),
            "text".into(),
            r#""alpha beta""#.into(),
        );
        assert_eq!(collect_ids(filter), vec![1]);
    }

    #[test]
    fn text_filter_ands_quoted_phrase_and_loose_term() {
        let nodes = vec![
            node_with_field(1, "text", FieldValue::String("exact phrase extra".into())),
            node_with_field(2, "text", FieldValue::String("exact phrase only".into())),
            node_with_field(3, "text", FieldValue::String("phrase exact extra".into())),
        ];
        let filter = PhysicalTextFilter::new(
            Box::new(VecOperator::from_nodes(nodes)),
            "text".into(),
            r#""exact phrase" extra"#.into(),
        );
        assert_eq!(collect_ids(filter), vec![1]);
    }

    #[test]
    fn text_filter_unclosed_quote_falls_back_to_term_matching() {
        let nodes = vec![
            node_with_field(1, "text", FieldValue::String("beta alpha".into())),
            node_with_field(2, "text", FieldValue::String("alpha only".into())),
        ];
        let filter = PhysicalTextFilter::new(
            Box::new(VecOperator::from_nodes(nodes)),
            "text".into(),
            r#""alpha beta"#.into(),
        );
        assert_eq!(collect_ids(filter), vec![1]);
    }

    #[test]
    fn text_filter_empty_or_whitespace_query_keeps_only_string_fields() {
        let nodes = vec![
            node_with_field(1, "bio", FieldValue::String("hello".into())),
            node_with_field(2, "bio", FieldValue::String(String::new())),
            node_with_field(3, "bio", FieldValue::Int(42)),
            UnifiedNode::new(4),
        ];
        let empty = PhysicalTextFilter::new(
            Box::new(VecOperator::from_nodes(nodes.clone())),
            "bio".into(),
            String::new(),
        );
        assert_eq!(collect_ids(empty), vec![1, 2]);

        let spaces = PhysicalTextFilter::new(
            Box::new(VecOperator::from_nodes(nodes)),
            "bio".into(),
            "   \t  ".into(),
        );
        assert_eq!(collect_ids(spaces), vec![1, 2]);
    }

    #[test]
    fn text_filter_skips_missing_and_non_string_fields() {
        let nodes = vec![
            UnifiedNode::new(1),
            node_with_field(2, "other", FieldValue::String("rust".into())),
            node_with_field(3, "bio", FieldValue::Int(1)),
            node_with_field(4, "bio", FieldValue::Float(1.5)),
            node_with_field(5, "bio", FieldValue::Bool(true)),
            node_with_field(6, "bio", FieldValue::Null),
            node_with_field(7, "bio", FieldValue::ListString(vec!["rust".into()])),
            node_with_field(8, "bio", FieldValue::String("rust".into())),
        ];
        let filter = PhysicalTextFilter::new(
            Box::new(VecOperator::from_nodes(nodes)),
            "bio".into(),
            "rust".into(),
        );
        assert_eq!(collect_ids(filter), vec![8]);
    }

    #[test]
    fn text_filter_matches_exact_field_key_without_stripping_alias() {
        let nodes = vec![
            node_with_field(1, "bio", FieldValue::String("rust".into())),
            node_with_field(2, "p.bio", FieldValue::String("rust".into())),
        ];
        // Unlike `PhysicalFilter::evaluate_condition`, `PhysicalTextFilter`
        // performs an exact `node.relational.get(&self.field)` lookup.
        let filter = PhysicalTextFilter::new(
            Box::new(VecOperator::from_nodes(nodes)),
            "p.bio".into(),
            "rust".into(),
        );
        assert_eq!(collect_ids(filter), vec![2]);
    }

    #[test]
    fn text_filter_handles_empty_child_and_chains_multiple_predicates() {
        let empty = PhysicalTextFilter::new(
            Box::new(VecOperator::from_nodes(Vec::new())),
            "bio".into(),
            "rust".into(),
        );
        assert!(collect_ids(empty).is_empty());

        let mut n1 = node_with_field(1, "title", FieldValue::String("memory engine".into()));
        n1.relational
            .insert("body".into(), FieldValue::String("hybrid search".into()));
        let mut n2 = node_with_field(2, "title", FieldValue::String("memory engine".into()));
        n2.relational
            .insert("body".into(), FieldValue::String("graph only".into()));
        let mut n3 = node_with_field(3, "title", FieldValue::String("other".into()));
        n3.relational
            .insert("body".into(), FieldValue::String("hybrid search".into()));

        let first = PhysicalTextFilter::new(
            Box::new(VecOperator::from_nodes(vec![n1, n2, n3])),
            "title".into(),
            "memory".into(),
        );
        let chained = PhysicalTextFilter::new(Box::new(first), "body".into(), "hybrid".into());
        assert_eq!(collect_ids(chained), vec![1]);
    }

    #[test]
    fn text_filter_forwards_open_close_and_propagates_child_errors() {
        let opened = Arc::new(AtomicBool::new(false));
        let closed = Arc::new(AtomicBool::new(false));
        let mut filter = PhysicalTextFilter::new(
            Box::new(VecOperator::with_flags(
                Vec::new(),
                opened.clone(),
                closed.clone(),
            )),
            "bio".into(),
            "rust".into(),
        );
        filter.open().expect("open");
        assert!(opened.load(Ordering::SeqCst));
        assert!(filter.next().expect("next").is_none());
        filter.close().expect("close");
        assert!(closed.load(Ordering::SeqCst));

        let mut fail_open = PhysicalTextFilter::new(
            Box::new(VecOperator::failing("open")),
            "bio".into(),
            "rust".into(),
        );
        assert!(fail_open.open().is_err());

        let mut fail_next = PhysicalTextFilter::new(
            Box::new(VecOperator::failing("next")),
            "bio".into(),
            "rust".into(),
        );
        assert!(fail_next.next().is_err());

        let mut fail_close = PhysicalTextFilter::new(
            Box::new(VecOperator::failing("close")),
            "bio".into(),
            "rust".into(),
        );
        assert!(fail_close.close().is_err());
    }
}
