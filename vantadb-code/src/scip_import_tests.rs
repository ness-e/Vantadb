//! Unit tests of the pure mapping helpers of the SCIP import: occurrence
//! spans (typed and legacy encodings) and moniker identity.

use super::*;
use scip::types::occurrence::Typed_range;
use scip::types::{Document, MultiLineRange, SingleLineRange};

fn typed(range: Typed_range) -> Occurrence {
    Occurrence {
        typed_range: Some(range),
        ..Default::default()
    }
}

#[test]
fn typed_single_line_range_is_one_based() {
    let occurrence = typed(Typed_range::SingleLineRange(SingleLineRange {
        line: 4,
        start_character: 2,
        end_character: 6,
        ..Default::default()
    }));
    assert_eq!(occurrence_span(&occurrence), Some((5, 5)));
}

#[test]
fn typed_multi_line_range_converts_half_open_to_inclusive() {
    let range = |end_line, end_character| {
        typed(Typed_range::MultiLineRange(MultiLineRange {
            start_line: 1,
            start_character: 2,
            end_line,
            end_character,
            ..Default::default()
        }))
    };
    assert_eq!(occurrence_span(&range(3, 7)), Some((2, 4)));
    assert_eq!(
        occurrence_span(&range(3, 0)),
        Some((2, 3)),
        "an end at column 0 of line 3 does not cover line 3"
    );
}

#[test]
#[allow(deprecated)] // the fixture sets the deprecated `range` field on purpose
fn legacy_range_is_the_fallback() {
    let single = Occurrence {
        range: vec![2, 0, 5],
        ..Default::default()
    };
    assert_eq!(occurrence_span(&single), Some((3, 3)));

    let multi = Occurrence {
        range: vec![1, 0, 3, 4],
        ..Default::default()
    };
    assert_eq!(occurrence_span(&multi), Some((2, 4)));

    // The typed encoding wins when both are present (scip.proto).
    let both = Occurrence {
        range: vec![0, 0, 1],
        typed_range: Some(Typed_range::SingleLineRange(SingleLineRange {
            line: 9,
            start_character: 0,
            end_character: 1,
            ..Default::default()
        })),
        ..Default::default()
    };
    assert_eq!(occurrence_span(&both), Some((10, 10)));
}

#[test]
fn empty_or_unknown_range_maps_to_nothing() {
    assert_eq!(occurrence_span(&Occurrence::default()), None);
}

#[test]
fn malformed_multi_line_ranges_are_rejected() {
    let inverted = typed(Typed_range::MultiLineRange(MultiLineRange {
        start_line: 5,
        start_character: 0,
        end_line: 2,
        end_character: 3,
        ..Default::default()
    }));
    assert_eq!(
        occurrence_span(&inverted),
        None,
        "an inverted range is not repaired"
    );

    let negative = typed(Typed_range::MultiLineRange(MultiLineRange {
        start_line: 1,
        start_character: 0,
        end_line: 2,
        end_character: -1,
        ..Default::default()
    }));
    assert_eq!(
        occurrence_span(&negative),
        None,
        "a negative offset is malformed"
    );
}

fn span(id: u128, start_line: u64, end_line: u64) -> SymbolSpan {
    SymbolSpan {
        id,
        start_line,
        end_line,
    }
}

#[test]
fn innermost_containing_refuses_a_tie() {
    let spans = [span(1, 1, 10), span(2, 1, 10)];
    assert_eq!(
        innermost_containing(&spans, 3, 4),
        None,
        "two equal containers: ambiguous, never an arbitrary pick"
    );
}

#[test]
fn innermost_containing_prefers_the_smaller_span_after_a_tie() {
    let spans = [span(1, 1, 10), span(2, 1, 10), span(3, 4, 6)];
    assert_eq!(
        innermost_containing(&spans, 5, 5),
        Some(3),
        "the tie of the outer spans must not poison the smaller one"
    );
}

#[test]
fn containment_is_inclusive() {
    let spans = [span(7, 2, 4)];
    assert_eq!(innermost_containing(&spans, 2, 4), Some(7));
    assert_eq!(innermost_containing(&spans, 1, 2), None);
    assert_eq!(innermost_containing(&spans, 4, 5), None);
}

fn definition_occurrence(symbol: &str) -> Occurrence {
    let mut occurrence = Occurrence {
        symbol: symbol.to_string(),
        symbol_roles: SymbolRole::Definition as i32,
        ..Default::default()
    };
    occurrence.set_single_line_range(SingleLineRange {
        line: 0,
        start_character: 0,
        end_character: 1,
        ..Default::default()
    });
    occurrence
}

#[test]
fn a_moniker_mapped_to_two_symbols_is_ambiguous() {
    let index = Index {
        documents: vec![
            Document {
                relative_path: "a.rs".into(),
                occurrences: vec![definition_occurrence("m")],
                ..Default::default()
            },
            Document {
                relative_path: "b.rs".into(),
                occurrences: vec![definition_occurrence("m")],
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let mut symbols = HashMap::new();
    symbols.insert("a.rs".to_string(), vec![span(1, 1, 3)]);
    symbols.insert("b.rs".to_string(), vec![span(2, 1, 3)]);
    let mut report = ScipImportReport::default();
    let definitions = resolve_definitions(&index, &symbols, &mut report);
    assert_eq!(
        definitions.get("m"),
        Some(&None),
        "two different symbols: never a winner"
    );
}

#[test]
fn an_unmapped_definition_poisons_its_moniker() {
    let index = Index {
        documents: vec![
            Document {
                relative_path: "a.rs".into(),
                occurrences: vec![definition_occurrence("m")],
                ..Default::default()
            },
            Document {
                relative_path: "b.rs".into(),
                occurrences: vec![definition_occurrence("m")],
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let mut symbols = HashMap::new();
    symbols.insert("a.rs".to_string(), vec![span(1, 1, 3)]);
    // The b.rs occurrence (line 1) falls outside this span.
    symbols.insert("b.rs".to_string(), vec![span(5, 5, 9)]);
    let mut report = ScipImportReport::default();
    let definitions = resolve_definitions(&index, &symbols, &mut report);
    assert_eq!(
        definitions.get("m"),
        Some(&None),
        "a definition we cannot place conflicts with the mapped one"
    );
}

#[test]
fn local_monikers_are_document_scoped() {
    assert_eq!(definition_key("a.rs", "local 0"), "a.rs\u{0}local 0");
    assert_ne!(
        definition_key("a.rs", "local 0"),
        definition_key("b.rs", "local 0"),
        "two documents can reuse the same local id"
    );
    assert_eq!(
        definition_key("a.rs", "rust cargo test 0.1 a/callee()."),
        definition_key("b.rs", "rust cargo test 0.1 a/callee()."),
        "a global moniker is unique across documents"
    );
}
