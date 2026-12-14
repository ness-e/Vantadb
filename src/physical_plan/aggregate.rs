//! Physical aggregation operator (WIRE-13 registry extension).
//!
//! Blocking Volcano wrapper: drains its child at `open()`, accumulates the
//! registered aggregates per group (first-seen order, same contract as
//! `PhysicalDedup`), and streams one synthetic `UnifiedNode` per group.
//! Synthetic rows carry [`SYNTHETIC_ROW_ID`] — a reserved id, never `0`, which
//! is the auto-assignment sentinel for a node that does not exist yet.
//!
//! Leaf note: this file depends only on `query` / `node` / `error` — the
//! registry compiler + cost model live in `operator_registry.rs`, so the
//! dependency runs one way (`registry → physical_plan`, never back).

use std::collections::HashMap;

use crate::error::Result;
use crate::node::{FieldValue, UnifiedNode};
use crate::query::{AggregateFunc, Condition, PhysicalOperator};

/// Id carried by every synthetic aggregate row (FIND-570).
///
/// The aggregate output is not a stored node: reusing `0` made it
/// indistinguishable from the auto-assignment sentinel (a record that does not
/// exist yet) on the `db.query()` surface. `u128::MAX` is reserved for this
/// marker: the SDK (`insert_node`) and IQL (`INSERT`) write paths reject it, so
/// a consumer can tell an aggregate row from a node those paths stored.
///
/// ponytail: a reserved id, not a flag — `NodeRecord` is public and a
/// `synthetic: bool` field would be an API change. Upgrade path: a typed flag
/// on `NodeRecord` if consumers need the distinction to survive a re-insert.
pub(crate) const SYNTHETIC_ROW_ID: u128 = u128::MAX;

/// Physical aggregation operator: one output row per group.
///
/// - Without `GROUP BY`: exactly one row over the whole input (COUNT 0 /
///   SUM/AVG/MIN/MAX null when the input is empty — SQL semantics).
/// - With `GROUP BY f1, f2, ...` (FIND-316): one row per distinct composite
///   key `Vec<FieldValue>`, in first-seen order (the same order pagination
///   later slices). Missing values and explicit `Null` share one group per
///   key position.
/// - Output fields: the group keys (when present) plus one field per
///   aggregate (`AggregateFunc::output_name`). SUM/AVG skip non-numeric
///   values (no coercion — type-strict, same convention as
///   `evaluate_condition`); MIN/MAX keep the first comparable kind seen
///   (String/Int/Float/Bool, Int↔Float exact) and ignore the rest.
/// - `HAVING` (FIND-316) filters materialized rows post-aggregation via
///   `evaluate_condition` (three-valued NULL logic, FIND-568).
pub struct PhysicalAggregate<'a> {
    /// Child operator.
    child: Box<dyn PhysicalOperator + 'a>,
    /// Aggregate functions to compute, in output order.
    funcs: Vec<AggregateFunc>,
    /// Group key fields in order; empty = single global group.
    group_by: Vec<String>,
    /// Post-aggregation relational filters over output/group fields.
    having: Vec<Condition>,
    /// Output rows materialized at `open()`.
    rows: Vec<UnifiedNode>,
    /// Emission cursor over `rows`.
    cursor: usize,
}

/// Per-aggregate accumulation state for one group.
#[derive(Default)]
struct Accumulator {
    /// `COUNT(*)`: every input row.
    count: u64,
    /// `COUNT(field)`: rows where the field is present and not `Null`.
    count_field: u64,
    /// `SUM`: integer total (saturating) while every contribution is `Int`.
    sum_int: i64,
    /// `SUM`: float total once a `Float` contribution arrives.
    sum_float: f64,
    /// Whether `sum_float` is authoritative (mixed or float-only input).
    sum_is_float: bool,
    /// Whether any numeric value contributed to `SUM`.
    sum_seen: bool,
    /// `AVG`: running mean of numeric contributions, updated as a convex
    /// combination so finite-but-huge inputs (2×1e308, or ±1e308 pairs)
    /// cannot overflow to ±Inf the way a summed total or a delta-subtraction
    /// would (review FIND-316).
    avg_mean: f64,
    /// `AVG`: number of numeric contributions (0 ⇒ Null, never divide by 0).
    avg_count: u64,
    /// `MIN`/`MAX`: current extreme comparable scalar, if any seen.
    extreme: Option<FieldValue>,
}

/// Canonicalize a group-key component for the `HashMap` key (review FIND-316).
///
/// `FieldValue` derives `PartialEq` (`-0.0 == 0.0`, `NaN != NaN`) but hashes
/// floats by `to_bits`, so Eq-equal keys can hash differently (duplicate
/// groups) and a `NaN` component can never be looked up again (empty rows,
/// unbounded groups). Normalizing at the aggregate boundary fixes both
/// without touching `node/`: `-0.0 → 0.0`, `NaN → Null` (groups with the
/// missing/null group), elementwise inside `ListFloat` too.
/// ponytail: normalization lives here, not in `FieldValue`'s Hash — changing
/// the hash would silently alter every other HashMap's behavior.
fn normalize_key_component(value: &FieldValue) -> FieldValue {
    fn norm_float(f: f64) -> Option<f64> {
        if f.is_nan() {
            None // caller maps to Null
        } else if f == 0.0 {
            Some(0.0)
        } else {
            Some(f)
        }
    }
    match value {
        FieldValue::Float(f) => norm_float(*f).map_or(FieldValue::Null, FieldValue::Float),
        FieldValue::ListFloat(values) => {
            // A NaN anywhere makes the list unhashable-by-Eq → null group.
            let normalized: Option<Vec<f64>> = values.iter().map(|f| norm_float(*f)).collect();
            normalized.map_or(FieldValue::Null, FieldValue::ListFloat)
        }
        _ => value.clone(),
    }
}

/// Ordering of two comparable scalars for MIN/MAX (FIND-316).
///
/// Same-kind String/Int/Float/Bool compare directly; Int↔Float uses the
/// exact `cmp_int_float` (FIND-157). Anything else (cross-kind, lists,
/// DateTime, Null) is `None` — the candidate is ignored, so the first
/// comparable kind wins deterministically instead of depending on arrival
/// order across kinds.
fn extreme_cmp(a: &FieldValue, b: &FieldValue) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering;
    match (a, b) {
        (FieldValue::Int(x), FieldValue::Int(y)) => Some(x.cmp(y)),
        (FieldValue::Float(x), FieldValue::Float(y)) => x.partial_cmp(y),
        (FieldValue::Int(x), FieldValue::Float(y)) => crate::physical_plan::cmp_int_float(*x, *y),
        (FieldValue::Float(x), FieldValue::Int(y)) => {
            crate::physical_plan::cmp_int_float(*y, *x).map(Ordering::reverse)
        }
        (FieldValue::String(x), FieldValue::String(y)) => Some(x.cmp(y)),
        (FieldValue::Bool(x), FieldValue::Bool(y)) => Some(x.cmp(y)),
        _ => None,
    }
}

impl Accumulator {
    /// Feed one input row into the per-function state.
    fn add(&mut self, node: &UnifiedNode, func: &AggregateFunc) {
        match func {
            AggregateFunc::Count => self.count += 1,
            AggregateFunc::CountField(field) => {
                if matches!(node.relational.get(field), Some(v) if *v != FieldValue::Null) {
                    self.count_field += 1;
                }
            }
            AggregateFunc::Sum(field) => {
                match node.relational.get(field) {
                    Some(FieldValue::Int(i)) => {
                        self.sum_seen = true;
                        if self.sum_is_float {
                            self.sum_float += *i as f64;
                        } else {
                            self.sum_int = self.sum_int.saturating_add(*i);
                        }
                    }
                    Some(FieldValue::Float(f)) => {
                        self.sum_seen = true;
                        if self.sum_is_float {
                            self.sum_float += *f;
                        } else {
                            self.sum_is_float = true;
                            self.sum_float = self.sum_int as f64 + *f;
                        }
                    }
                    // Missing / Null / non-numeric: ignored (no coercion).
                    _ => {}
                }
            }
            AggregateFunc::Avg(field) => {
                let x = match node.relational.get(field) {
                    Some(FieldValue::Int(i)) => Some(*i as f64),
                    Some(FieldValue::Float(f)) if f.is_finite() => Some(*f),
                    _ => None,
                };
                if let Some(x) = x {
                    self.avg_count += 1;
                    // Convex-combination update (weights sum to 1): no
                    // subtraction of opposite-sign extremes (which would
                    // overflow: 1e308 - (-1e308) = +inf), so the running
                    // mean stays within the input magnitude range.
                    let n = self.avg_count as f64;
                    self.avg_mean = self.avg_mean * (1.0 - 1.0 / n) + x / n;
                }
            }
            AggregateFunc::Min(field) | AggregateFunc::Max(field) => {
                let is_min = matches!(func, AggregateFunc::Min(_));
                // Non-finite floats are NOT comparable contributions at all
                // (neither seed nor candidate) — otherwise the result would
                // depend on arrival order ([+Inf, 5] vs [5, +Inf]).
                let candidate = match node.relational.get(field) {
                    Some(FieldValue::Float(f)) if !f.is_finite() => None,
                    other => other,
                };
                if let Some(candidate) = candidate {
                    match &self.extreme {
                        None => {
                            // NaN never seeds (no total order — seeding would
                            // poison MIN/MAX forever); non-finite Floats are
                            // not comparable contributions.
                            let seedable = match candidate {
                                FieldValue::Float(f) => f.is_finite(),
                                FieldValue::String(_)
                                | FieldValue::Int(_)
                                | FieldValue::Bool(_) => true,
                                _ => false,
                            };
                            if seedable {
                                self.extreme = Some(candidate.clone());
                            }
                        }
                        Some(current) => {
                            if let Some(ord) = extreme_cmp(candidate, current) {
                                use std::cmp::Ordering;
                                if (is_min && ord == Ordering::Less)
                                    || (!is_min && ord == Ordering::Greater)
                                {
                                    self.extreme = Some(candidate.clone());
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Final value for `func` from this accumulator.
    fn finish(&self, func: &AggregateFunc) -> FieldValue {
        match func {
            AggregateFunc::Count => FieldValue::Int(self.count as i64),
            AggregateFunc::CountField(_) => FieldValue::Int(self.count_field as i64),
            AggregateFunc::Sum(_) => {
                if !self.sum_seen {
                    FieldValue::Null
                } else if self.sum_is_float {
                    FieldValue::Float(self.sum_float)
                } else {
                    FieldValue::Int(self.sum_int)
                }
            }
            AggregateFunc::Avg(_) => {
                if self.avg_count == 0 {
                    FieldValue::Null
                } else {
                    FieldValue::Float(self.avg_mean)
                }
            }
            AggregateFunc::Min(_) | AggregateFunc::Max(_) => {
                self.extreme.clone().unwrap_or(FieldValue::Null)
            }
        }
    }
}

/// Cap for the distinct groups a `PhysicalAggregate` may accumulate.
///
/// `memory-budget.md` R-4 (FIND-561): the group map is data-dependent and had
/// no ceiling. ~1M groups ≈ 100 MB (key + one accumulator per function); past
/// it the query fails instead of growing until the process dies.
pub(crate) const MAX_AGGREGATE_GROUPS: usize = 1_000_000;

impl<'a> PhysicalAggregate<'a> {
    /// Create a new aggregation operator over `child`.
    ///
    /// `group_by` is the ordered composite key list (FIND-316; empty =
    /// single global group) and `having` the post-aggregation filters.
    /// Callers in-tree: the registry compiler and this module's tests.
    pub fn new(
        child: Box<dyn PhysicalOperator + 'a>,
        funcs: Vec<AggregateFunc>,
        group_by: Vec<String>,
        having: Vec<Condition>,
    ) -> Self {
        Self {
            child,
            funcs,
            group_by,
            having,
            rows: Vec::new(),
            cursor: 0,
        }
    }
}

impl PhysicalOperator for PhysicalAggregate<'_> {
    // ponytail: blocking materialization — groups are accumulated in memory at
    // `open()` (group cardinality is data-dependent; the Volcano stream has no
    // spill). Upgrade path: hash-partitioned streaming if a bench ever shows
    // this as a bottleneck (Regla 9: no benchmark, no claim).
    fn open(&mut self) -> Result<()> {
        // Programmatic-AST validation (review FIND-316 #7): the parser
        // rejects these loud, but `LogicalOperator::Aggregate` is public —
        // a programmatic plan must fail here instead of silently dropping
        // every group or overwriting a group key with an aggregate output.
        let collides = self
            .group_by
            .iter()
            .any(|field| self.funcs.iter().any(|func| func.output_name() == *field));
        let bad_having = self.having.iter().any(|cond| match cond {
            Condition::Relational(field, _, _) => {
                !self.group_by.contains(field)
                    && !self.funcs.iter().any(|func| func.output_name() == *field)
            }
            _ => true,
        });
        if collides || bad_having {
            return Err(crate::error::Error::Schema(
                "invalid aggregate plan: group field collides with an aggregate \
                 output name, or HAVING references a non-relational/unknown field"
                    .to_string(),
            ));
        }
        self.child.open()?;
        self.rows.clear();
        self.cursor = 0;

        // Drain the child into per-group accumulators (first-seen order).
        // Composite key (FIND-316): one FieldValue per group field, missing
        // and explicit Null collapsing per position; empty vec = global.
        let mut order: Vec<Vec<FieldValue>> = Vec::new();
        let mut groups: HashMap<Vec<FieldValue>, Vec<Accumulator>> = HashMap::new();
        // FIND-561 (P2-01 R2): the key cap counts keys, and a 10 MB string key
        // counted as one. Group keys are resident twice (map key + `order`
        // clone), so both copies are charged — every component now.
        let mut key_bytes = 0usize;
        while let Some(node) = self.child.next()? {
            let key: Vec<FieldValue> = self
                .group_by
                .iter()
                .map(|field| {
                    node.relational
                        .get(field)
                        .map_or(FieldValue::Null, normalize_key_component)
                })
                .collect();
            if !groups.contains_key(&key) {
                for component in &key {
                    key_bytes = key_bytes
                        .saturating_add(2 * crate::physical_plan::field_value_heap(component));
                }
                crate::physical_plan::ensure_materialization_cap("GROUP BY keys", key_bytes)?;
            }
            if !groups.contains_key(&key) && groups.len() >= MAX_AGGREGATE_GROUPS {
                return Err(crate::error::Error::ResourceLimit(format!(
                    "GROUP BY exceeded the {MAX_AGGREGATE_GROUPS} group cap (FIND-561): \
                     narrow the query with WHERE/LIMIT"
                )));
            }
            let states = groups.entry(key.clone()).or_insert_with(|| {
                order.push(key.clone());
                (0..self.funcs.len())
                    .map(|_| Accumulator::default())
                    .collect()
            });
            for (state, func) in states.iter_mut().zip(&self.funcs) {
                state.add(&node, func);
            }
        }
        // Note: the child is NOT closed here — `close()` propagates to it
        // (same convention as `PhysicalSort`, the other blocking operator).

        // Without GROUP BY the global aggregate always yields exactly one row
        // (SQL: COUNT over an empty input is 0, SUM is null).
        if self.group_by.is_empty() && groups.is_empty() {
            order.push(Vec::new());
            groups.insert(
                Vec::new(),
                (0..self.funcs.len())
                    .map(|_| Accumulator::default())
                    .collect(),
            );
        }

        // HAVING (FIND-316): post-aggregation filter over the materialized
        // row (output names + group keys), AND semantics, three-valued
        // NULL logic via the shared `evaluate_condition` (FIND-568).
        let passes_having = |row: &UnifiedNode| {
            self.having.iter().all(|cond| match cond {
                Condition::Relational(field, op, expected) => {
                    super::filter::evaluate_condition(row, field, op, expected)
                }
                // Parser only admits Relational HAVING; other variants are
                // unreachable from IQL and treated as non-matching (loud at
                // parse time, never silently true here).
                _ => false,
            })
        };

        // Materialize one synthetic row per group (first-seen order — also
        // the pagination order applied downstream by Limit/Offset).
        for key in order {
            let states = groups.remove(&key).unwrap_or_default();
            let mut row = UnifiedNode::new(SYNTHETIC_ROW_ID);
            for (field, value) in self.group_by.iter().zip(&key) {
                row.relational.insert(field.clone(), value.clone());
            }
            for (state, func) in states.iter().zip(&self.funcs) {
                row.relational
                    .insert(func.output_name(), state.finish(func));
            }
            if passes_having(&row) {
                self.rows.push(row);
            }
        }
        Ok(())
    }

    fn next(&mut self) -> Result<Option<UnifiedNode>> {
        if self.cursor < self.rows.len() {
            let row = self.rows[self.cursor].clone();
            self.cursor += 1;
            return Ok(Some(row));
        }
        Ok(None)
    }

    fn close(&mut self) -> Result<()> {
        self.rows.clear();
        self.cursor = 0;
        self.child.close()
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;
    use crate::error::Result as CrateResult;
    use crate::node::{FieldValue, UnifiedNode};
    use crate::query::AggregateFunc;

    struct MockScan {
        nodes: Vec<UnifiedNode>,
        saved: Vec<UnifiedNode>,
        cursor: usize,
    }

    impl MockScan {
        fn new(nodes: Vec<UnifiedNode>) -> Self {
            let saved = nodes.clone();
            Self {
                nodes,
                saved,
                cursor: 0,
            }
        }
    }

    impl PhysicalOperator for MockScan {
        fn open(&mut self) -> CrateResult<()> {
            self.nodes = self.saved.clone();
            self.cursor = 0;
            Ok(())
        }
        fn next(&mut self) -> CrateResult<Option<UnifiedNode>> {
            if self.cursor < self.nodes.len() {
                let node = self.nodes[self.cursor].clone();
                self.cursor += 1;
                Ok(Some(node))
            } else {
                Ok(None)
            }
        }
        fn close(&mut self) -> CrateResult<()> {
            self.nodes.clear();
            Ok(())
        }
    }

    fn node_with(id: u128, key: &str, val: FieldValue) -> UnifiedNode {
        let mut node = UnifiedNode::new(id);
        node.relational.insert(key.into(), val);
        node
    }

    fn aggregate(
        child: MockScan,
        funcs: Vec<AggregateFunc>,
        group_by: Option<&str>,
    ) -> PhysicalAggregate<'static> {
        PhysicalAggregate::new(
            Box::new(child),
            funcs,
            group_by
                .map(|field| vec![field.to_string()])
                .unwrap_or_default(),
            vec![],
        )
    }

    fn aggregate_multi(
        child: MockScan,
        funcs: Vec<AggregateFunc>,
        group_by: Vec<String>,
        having: Vec<crate::query::Condition>,
    ) -> PhysicalAggregate<'static> {
        PhysicalAggregate::new(Box::new(child), funcs, group_by, having)
    }

    fn drain(op: &mut dyn PhysicalOperator) -> Vec<UnifiedNode> {
        let mut out = Vec::new();
        while let Some(node) = op.next().unwrap() {
            out.push(node);
        }
        out
    }

    #[test]
    fn aggregate_counts_all_rows_without_group_by() {
        let child = MockScan::new(vec![
            UnifiedNode::new(1),
            UnifiedNode::new(2),
            UnifiedNode::new(3),
        ]);
        let mut op = aggregate(child, vec![AggregateFunc::Count], None);
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(rows.len(), 1, "global aggregate yields one row");
        assert_eq!(
            SYNTHETIC_ROW_ID,
            u128::MAX,
            "the documented decimal in docs/api/IQL.md is pinned to the constant"
        );
        assert_eq!(
            rows[0].id, SYNTHETIC_ROW_ID,
            "synthetic rows carry the reserved synthetic id, not the auto-assign sentinel 0"
        );
        assert_eq!(rows[0].relational.get("count"), Some(&FieldValue::Int(3)));
    }

    #[test]
    fn aggregate_count_field_ignores_missing_and_null() {
        let mut missing = UnifiedNode::new(2);
        missing
            .relational
            .insert("other".into(), FieldValue::Int(1));
        let child = MockScan::new(vec![
            node_with(1, "email", FieldValue::String("a@x".into())),
            missing,
            node_with(3, "email", FieldValue::Null),
            node_with(4, "email", FieldValue::String("b@x".into())),
        ]);
        let mut op = aggregate(child, vec![AggregateFunc::CountField("email".into())], None);
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].relational.get("count_email"),
            Some(&FieldValue::Int(2)),
            "missing and explicit null do not count"
        );
    }

    #[test]
    fn aggregate_sum_int_accumulates_as_int() {
        let child = MockScan::new(vec![
            node_with(1, "amount", FieldValue::Int(10)),
            node_with(2, "amount", FieldValue::Int(20)),
            node_with(3, "amount", FieldValue::Int(30)),
        ]);
        let mut op = aggregate(child, vec![AggregateFunc::Sum("amount".into())], None);
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("sum_amount"),
            Some(&FieldValue::Int(60))
        );
    }

    #[test]
    fn aggregate_sum_mixed_int_and_float_promotes_to_float() {
        let child = MockScan::new(vec![
            node_with(1, "amount", FieldValue::Int(10)),
            node_with(2, "amount", FieldValue::Float(2.5)),
        ]);
        let mut op = aggregate(child, vec![AggregateFunc::Sum("amount".into())], None);
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("sum_amount"),
            Some(&FieldValue::Float(12.5))
        );
    }

    #[test]
    fn aggregate_sum_skips_non_numeric_values() {
        let mut missing = UnifiedNode::new(4);
        missing
            .relational
            .insert("other".into(), FieldValue::Int(1));
        let child = MockScan::new(vec![
            node_with(1, "amount", FieldValue::Int(10)),
            node_with(2, "amount", FieldValue::String("n/a".into())),
            node_with(3, "amount", FieldValue::Bool(true)),
            missing,
        ]);
        let mut op = aggregate(child, vec![AggregateFunc::Sum("amount".into())], None);
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("sum_amount"),
            Some(&FieldValue::Int(10)),
            "only numeric contributions count"
        );
    }

    #[test]
    fn aggregate_sum_all_non_numeric_is_null() {
        let child = MockScan::new(vec![
            node_with(1, "amount", FieldValue::String("n/a".into())),
            node_with(2, "amount", FieldValue::Null),
        ]);
        let mut op = aggregate(child, vec![AggregateFunc::Sum("amount".into())], None);
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("sum_amount"),
            Some(&FieldValue::Null),
            "no numeric contribution -> null (SQL)"
        );
    }

    #[test]
    fn aggregate_group_by_emits_first_seen_order() {
        let child = MockScan::new(vec![
            node_with(1, "category", FieldValue::String("b".into())),
            node_with(2, "category", FieldValue::String("a".into())),
            node_with(3, "category", FieldValue::String("b".into())),
        ]);
        let mut op = aggregate(child, vec![AggregateFunc::Count], Some("category"));
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(rows.len(), 2, "one row per distinct key");
        assert_eq!(
            rows[0].relational.get("category"),
            Some(&FieldValue::String("b".into())),
            "first-seen order preserved"
        );
        assert_eq!(rows[0].relational.get("count"), Some(&FieldValue::Int(2)));
        assert_eq!(
            rows[1].relational.get("category"),
            Some(&FieldValue::String("a".into()))
        );
        assert_eq!(rows[1].relational.get("count"), Some(&FieldValue::Int(1)));
    }

    #[test]
    fn aggregate_group_by_missing_field_shares_null_group() {
        let mut missing = UnifiedNode::new(1);
        missing
            .relational
            .insert("other".into(), FieldValue::Int(1));
        let child = MockScan::new(vec![
            missing,
            node_with(2, "category", FieldValue::Null),
            node_with(3, "category", FieldValue::String("x".into())),
        ]);
        let mut op = aggregate(child, vec![AggregateFunc::Count], Some("category"));
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(rows.len(), 2, "missing and null collapse into one group");
        assert_eq!(rows[0].relational.get("category"), Some(&FieldValue::Null));
        assert_eq!(rows[0].relational.get("count"), Some(&FieldValue::Int(2)));
    }

    #[test]
    fn aggregate_without_group_by_empty_input_yields_one_row() {
        let child = MockScan::new(vec![]);
        let mut op = aggregate(
            child,
            vec![AggregateFunc::Count, AggregateFunc::Sum("amount".into())],
            None,
        );
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows.len(),
            1,
            "global aggregate over empty input is one row"
        );
        assert_eq!(rows[0].relational.get("count"), Some(&FieldValue::Int(0)));
        assert_eq!(
            rows[0].relational.get("sum_amount"),
            Some(&FieldValue::Null)
        );
    }

    #[test]
    fn aggregate_group_by_empty_input_yields_zero_rows() {
        let child = MockScan::new(vec![]);
        let mut op = aggregate(child, vec![AggregateFunc::Count], Some("category"));
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert!(rows.is_empty(), "no groups over empty input");
    }

    #[test]
    fn aggregate_multiple_funcs_share_one_row() {
        let child = MockScan::new(vec![
            node_with(1, "amount", FieldValue::Int(5)),
            node_with(2, "amount", FieldValue::Int(7)),
        ]);
        let mut op = aggregate(
            child,
            vec![
                AggregateFunc::Count,
                AggregateFunc::CountField("amount".into()),
                AggregateFunc::Sum("amount".into()),
            ],
            None,
        );
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].relational.get("count"), Some(&FieldValue::Int(2)));
        assert_eq!(
            rows[0].relational.get("count_amount"),
            Some(&FieldValue::Int(2))
        );
        assert_eq!(
            rows[0].relational.get("sum_amount"),
            Some(&FieldValue::Int(12))
        );
    }

    #[test]
    fn aggregate_reopen_resets_accumulators() {
        let child = MockScan::new(vec![node_with(1, "amount", FieldValue::Int(5))]);
        let mut op = aggregate(child, vec![AggregateFunc::Count], None);
        op.open().unwrap();
        assert_eq!(
            op.next().unwrap().unwrap().relational.get("count"),
            Some(&FieldValue::Int(1))
        );
        op.close().unwrap();
        op.open().unwrap();
        assert_eq!(
            op.next().unwrap().unwrap().relational.get("count"),
            Some(&FieldValue::Int(1)),
            "count resets on reopen"
        );
        op.close().unwrap();
    }

    #[test]
    fn aggregate_avg_ignores_non_numeric_and_null_when_none() {
        let child = MockScan::new(vec![
            node_with(1, "amount", FieldValue::Int(10)),
            node_with(2, "amount", FieldValue::Float(20.0)),
            node_with(3, "amount", FieldValue::String("n/a".into())),
        ]);
        let mut op = aggregate(child, vec![AggregateFunc::Avg("amount".into())], None);
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("avg_amount"),
            Some(&FieldValue::Float(15.0)),
            "mean over numeric contributions only"
        );

        let child = MockScan::new(vec![node_with(1, "amount", FieldValue::Null)]);
        let mut op = aggregate(child, vec![AggregateFunc::Avg("amount".into())], None);
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("avg_amount"),
            Some(&FieldValue::Null),
            "no numeric contribution -> null, never divide by zero"
        );
    }

    #[test]
    fn aggregate_min_max_mixed_numeric_and_strings() {
        let child = MockScan::new(vec![
            node_with(1, "amount", FieldValue::Int(10)),
            node_with(2, "amount", FieldValue::Float(2.5)),
            node_with(3, "amount", FieldValue::Int(7)),
        ]);
        let mut op = aggregate(
            child,
            vec![
                AggregateFunc::Min("amount".into()),
                AggregateFunc::Max("amount".into()),
            ],
            None,
        );
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("min_amount"),
            Some(&FieldValue::Float(2.5)),
            "Int/Float compare in the real domain"
        );
        assert_eq!(
            rows[0].relational.get("max_amount"),
            Some(&FieldValue::Int(10))
        );

        let child = MockScan::new(vec![
            node_with(1, "name", FieldValue::String("b".into())),
            node_with(2, "name", FieldValue::String("a".into())),
        ]);
        let mut op = aggregate(
            child,
            vec![
                AggregateFunc::Min("name".into()),
                AggregateFunc::Max("name".into()),
            ],
            None,
        );
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("min_name"),
            Some(&FieldValue::String("a".into()))
        );
        assert_eq!(
            rows[0].relational.get("max_name"),
            Some(&FieldValue::String("b".into()))
        );
    }

    #[test]
    fn aggregate_multi_group_by_composite_first_seen() {
        fn row(id: u128, cat: &str, region: &str) -> UnifiedNode {
            let mut node = UnifiedNode::new(id);
            node.relational
                .insert("category".into(), FieldValue::String(cat.into()));
            node.relational
                .insert("region".into(), FieldValue::String(region.into()));
            node.relational.insert("amount".into(), FieldValue::Int(1));
            node
        }
        let child = MockScan::new(vec![
            row(1, "a", "x"),
            row(2, "a", "y"),
            row(3, "a", "x"),
            row(4, "b", "x"),
        ]);
        let mut op = aggregate_multi(
            child,
            vec![AggregateFunc::Count, AggregateFunc::Sum("amount".into())],
            vec!["category".into(), "region".into()],
            vec![],
        );
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(rows.len(), 3, "one row per composite key");
        assert_eq!(
            rows[0].relational.get("category"),
            Some(&FieldValue::String("a".into()))
        );
        assert_eq!(
            rows[0].relational.get("region"),
            Some(&FieldValue::String("x".into()))
        );
        assert_eq!(rows[0].relational.get("count"), Some(&FieldValue::Int(2)));
        assert_eq!(
            rows[1].relational.get("region"),
            Some(&FieldValue::String("y".into()))
        );
        assert_eq!(rows[1].relational.get("count"), Some(&FieldValue::Int(1)));
    }

    #[test]
    fn aggregate_having_filters_groups_post_aggregation() {
        use crate::query::{Condition, RelOp};
        let child = MockScan::new(vec![
            node_with(1, "category", FieldValue::String("a".into())),
            node_with(2, "category", FieldValue::String("a".into())),
            node_with(3, "category", FieldValue::String("b".into())),
        ]);
        let mut op = aggregate_multi(
            child,
            vec![AggregateFunc::Count],
            vec!["category".into()],
            vec![Condition::Relational(
                "count".into(),
                RelOp::Gte,
                FieldValue::Int(2),
            )],
        );
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(rows.len(), 1, "only group a survives HAVING count >= 2");
        assert_eq!(
            rows[0].relational.get("category"),
            Some(&FieldValue::String("a".into()))
        );
    }

    #[test]
    fn aggregate_avg_empty_scan_is_null_and_huge_inputs_do_not_overflow() {
        // Global aggregate over an empty scan: exactly one Null row.
        let mut op = aggregate(
            MockScan::new(vec![]),
            vec![AggregateFunc::Avg("amount".into())],
            None,
        );
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].relational.get("avg_amount"),
            Some(&FieldValue::Null)
        );

        // Incremental mean: [1e308, 1e308] stays finite (a summed total
        // would overflow to +Inf).
        let child = MockScan::new(vec![
            node_with(1, "amount", FieldValue::Float(1e308)),
            node_with(2, "amount", FieldValue::Float(1e308)),
        ]);
        let mut op = aggregate(child, vec![AggregateFunc::Avg("amount".into())], None);
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("avg_amount"),
            Some(&FieldValue::Float(1e308))
        );

        // Opposite-sign extremes: the delta (x - mean) would overflow to
        // ±Inf; the convex-combination update yields the true mean 0.0.
        let child = MockScan::new(vec![
            node_with(1, "amount", FieldValue::Float(1e308)),
            node_with(2, "amount", FieldValue::Float(-1e308)),
        ]);
        let mut op = aggregate(child, vec![AggregateFunc::Avg("amount".into())], None);
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("avg_amount"),
            Some(&FieldValue::Float(0.0)),
            "opposite-sign extremes must not overflow the running mean"
        );
    }

    #[test]
    fn aggregate_min_max_nan_seed_cross_kind_and_bool() {
        // NaN never seeds the extreme; a later finite value wins.
        let child = MockScan::new(vec![
            node_with(1, "amount", FieldValue::Float(f64::NAN)),
            node_with(2, "amount", FieldValue::Float(5.0)),
        ]);
        let mut op = aggregate(
            child,
            vec![
                AggregateFunc::Min("amount".into()),
                AggregateFunc::Max("amount".into()),
            ],
            None,
        );
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("min_amount"),
            Some(&FieldValue::Float(5.0)),
            "NaN must not poison MIN/MAX"
        );
        assert_eq!(
            rows[0].relational.get("max_amount"),
            Some(&FieldValue::Float(5.0))
        );

        // ±Inf are ignored in BOTH arrival orders (order-independent):
        // [+Inf, 5] and [5, +Inf] both give MAX 5.0; [+Inf, -Inf] -> Null.
        for values in [vec![f64::INFINITY, 5.0], vec![5.0, f64::INFINITY]] {
            let child = MockScan::new(
                values
                    .iter()
                    .enumerate()
                    .map(|(i, v)| node_with(i as u128 + 1, "amount", FieldValue::Float(*v)))
                    .collect(),
            );
            let mut op = aggregate(child, vec![AggregateFunc::Max("amount".into())], None);
            op.open().unwrap();
            let rows = drain(&mut op);
            op.close().unwrap();
            assert_eq!(
                rows[0].relational.get("max_amount"),
                Some(&FieldValue::Float(5.0)),
                "+Inf must never win MAX regardless of arrival order"
            );
        }
        let child = MockScan::new(vec![
            node_with(1, "amount", FieldValue::Float(f64::INFINITY)),
            node_with(2, "amount", FieldValue::Float(f64::NEG_INFINITY)),
        ]);
        let mut op = aggregate(
            child,
            vec![
                AggregateFunc::Min("amount".into()),
                AggregateFunc::Max("amount".into()),
            ],
            None,
        );
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("min_amount"),
            Some(&FieldValue::Null)
        );
        assert_eq!(
            rows[0].relational.get("max_amount"),
            Some(&FieldValue::Null)
        );

        // First comparable kind wins: Int after String is ignored.
        let child = MockScan::new(vec![
            node_with(1, "name", FieldValue::String("b".into())),
            node_with(2, "name", FieldValue::Int(5)),
            node_with(3, "name", FieldValue::String("a".into())),
        ]);
        let mut op = aggregate(
            child,
            vec![
                AggregateFunc::Min("name".into()),
                AggregateFunc::Max("name".into()),
            ],
            None,
        );
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("min_name"),
            Some(&FieldValue::String("a".into()))
        );
        assert_eq!(
            rows[0].relational.get("max_name"),
            Some(&FieldValue::String("b".into()))
        );

        // Bool orders false < true.
        let child = MockScan::new(vec![
            node_with(1, "flag", FieldValue::Bool(true)),
            node_with(2, "flag", FieldValue::Bool(false)),
        ]);
        let mut op = aggregate(
            child,
            vec![
                AggregateFunc::Min("flag".into()),
                AggregateFunc::Max("flag".into()),
            ],
            None,
        );
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(
            rows[0].relational.get("min_flag"),
            Some(&FieldValue::Bool(false))
        );
        assert_eq!(
            rows[0].relational.get("max_flag"),
            Some(&FieldValue::Bool(true))
        );
    }

    #[test]
    fn aggregate_float_keys_canonicalize_neg_zero_and_nan() {
        // -0.0 and 0.0 are Eq but hash by bits: canonicalization must yield
        // ONE group. NaN groups with the null group and still emits fields.
        let child = MockScan::new(vec![
            node_with(1, "score", FieldValue::Float(-0.0)),
            node_with(2, "score", FieldValue::Float(0.0)),
            node_with(3, "score", FieldValue::Float(f64::NAN)),
            node_with(4, "score", FieldValue::Float(f64::NAN)),
        ]);
        let mut op = aggregate(child, vec![AggregateFunc::Count], Some("score"));
        op.open().unwrap();
        let rows = drain(&mut op);
        op.close().unwrap();
        assert_eq!(rows.len(), 2, "zero group + NaN-as-null group");
        assert_eq!(rows[0].relational.get("count"), Some(&FieldValue::Int(2)));
        assert_eq!(
            rows[1].relational.get("score"),
            Some(&FieldValue::Null),
            "NaN canonicalizes to the null group"
        );
        assert_eq!(
            rows[1].relational.get("count"),
            Some(&FieldValue::Int(2)),
            "NaN rows still carry their aggregate fields (no empty row)"
        );
    }

    #[test]
    fn aggregate_programmatic_bad_having_is_loud_error() {
        use crate::query::{Condition, RelOp};
        let mut op = aggregate_multi(
            MockScan::new(vec![node_with(
                1,
                "category",
                FieldValue::String("a".into()),
            )]),
            vec![AggregateFunc::Count],
            vec!["category".into()],
            vec![Condition::Relational(
                "unknown_field".into(),
                RelOp::Gt,
                FieldValue::Int(1),
            )],
        );
        assert!(op.open().is_err(), "unknown HAVING field must fail loud");
        let _ = op.close();
    }
}
