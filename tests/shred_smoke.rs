#![allow(clippy::expect_used, clippy::unwrap_used)]
//! Smoke tests for the public pure surface of `src/shred` (FIND-403).
//!
//! The row store internals (`filter_verdict`, encode/decode) are `pub(crate)`
//! and already covered by their inline tests (`src/shred/mod.rs:1106-1172`).
//! From another crate only the pure contract is reachable: type inference,
//! scalar matching, the frozen on-disk discriminants and the schema type.

use vantadb::query::RelOp;
use vantadb::shred::{
    infer_field_type, matches_shredded, ShreddedField, ShreddedFieldType, ShreddedSchema,
};
use vantadb::Value;

#[test]
fn infer_field_type_maps_scalars_and_omits_everything_else() {
    assert_eq!(infer_field_type(&Value::Int(1)), ShreddedFieldType::I64);
    assert_eq!(infer_field_type(&Value::Float(1.5)), ShreddedFieldType::F64);
    assert_eq!(
        infer_field_type(&Value::Bool(true)),
        ShreddedFieldType::Bool
    );
    assert_eq!(
        infer_field_type(&Value::String("x".into())),
        ShreddedFieldType::String
    );
    // Non-scalar values become the omitted-field marker, never a column.
    assert_eq!(infer_field_type(&Value::Null), ShreddedFieldType::Null);
    assert_eq!(
        infer_field_type(&Value::ListString(vec!["a".into()])),
        ShreddedFieldType::Null
    );
    assert_eq!(
        infer_field_type(&Value::ListInt(vec![1, 2])),
        ShreddedFieldType::Null
    );
}

#[test]
fn on_disk_discriminants_are_frozen() {
    // The persisted tag IS the discriminant value: renumbering would silently
    // corrupt every shredded row. (The cast also works without `repr(u8)`, so
    // this pins the values, not the representation attribute.)
    assert_eq!(ShreddedFieldType::I64 as u8, 0);
    assert_eq!(ShreddedFieldType::F64 as u8, 1);
    assert_eq!(ShreddedFieldType::Bool as u8, 2);
    assert_eq!(ShreddedFieldType::String as u8, 3);
    assert_eq!(ShreddedFieldType::Null as u8, 4);
}

#[test]
fn i64_field_supports_all_six_operators() {
    let field = ShreddedField::I64(10);
    assert!(matches_shredded(&field, &RelOp::Eq, &Value::Int(10)));
    assert!(!matches_shredded(&field, &RelOp::Eq, &Value::Int(11)));
    assert!(matches_shredded(&field, &RelOp::Neq, &Value::Int(11)));
    assert!(matches_shredded(&field, &RelOp::Gt, &Value::Int(9)));
    assert!(!matches_shredded(&field, &RelOp::Gt, &Value::Int(10)));
    assert!(matches_shredded(&field, &RelOp::Lt, &Value::Int(11)));
    assert!(matches_shredded(&field, &RelOp::Gte, &Value::Int(10)));
    assert!(matches_shredded(&field, &RelOp::Lte, &Value::Int(10)));
}

#[test]
fn f64_field_supports_all_six_operators() {
    let field = ShreddedField::F64(1.5);
    assert!(matches_shredded(&field, &RelOp::Eq, &Value::Float(1.5)));
    assert!(matches_shredded(&field, &RelOp::Neq, &Value::Float(2.0)));
    assert!(matches_shredded(&field, &RelOp::Gt, &Value::Float(1.4)));
    assert!(matches_shredded(&field, &RelOp::Lt, &Value::Float(1.6)));
    assert!(matches_shredded(&field, &RelOp::Gte, &Value::Float(1.5)));
    assert!(matches_shredded(&field, &RelOp::Lte, &Value::Float(1.5)));
}

#[test]
fn bool_and_string_only_support_eq_and_neq() {
    assert!(matches_shredded(
        &ShreddedField::Bool(true),
        &RelOp::Eq,
        &Value::Bool(true)
    ));
    assert!(matches_shredded(
        &ShreddedField::Bool(true),
        &RelOp::Neq,
        &Value::Bool(false)
    ));
    assert!(
        !matches_shredded(&ShreddedField::Bool(true), &RelOp::Gt, &Value::Bool(false)),
        "ordering is undefined for bool"
    );

    let field = ShreddedField::String("x".into());
    assert!(matches_shredded(
        &field,
        &RelOp::Eq,
        &Value::String("x".into())
    ));
    assert!(matches_shredded(
        &field,
        &RelOp::Neq,
        &Value::String("y".into())
    ));
    assert!(
        !matches_shredded(&field, &RelOp::Gt, &Value::String("y".into())),
        "ordering is undefined for string"
    );
}

#[test]
fn type_mismatches_and_null_markers_never_match() {
    // Mismatched value types are false, not a coercion.
    assert!(!matches_shredded(
        &ShreddedField::I64(1),
        &RelOp::Eq,
        &Value::Float(1.0)
    ));
    assert!(!matches_shredded(
        &ShreddedField::String("1".into()),
        &RelOp::Eq,
        &Value::Int(1)
    ));
    // A Null marker means "omitted": the fast path must not answer, it delegates.
    assert!(!matches_shredded(
        &ShreddedField::Null,
        &RelOp::Eq,
        &Value::Null
    ));
}

#[test]
fn schema_starts_empty_and_records_inferred_types() {
    let mut schema = ShreddedSchema::default();
    assert!(schema.fields.is_empty());
    schema
        .fields
        .insert("age".into(), infer_field_type(&Value::Int(42)));
    schema.fields.insert(
        "tags".into(),
        infer_field_type(&Value::ListString(vec!["a".into()])),
    );
    assert_eq!(schema.fields.get("age"), Some(&ShreddedFieldType::I64));
    // Non-scalars are recorded as the omitted marker, never as a column type.
    assert_eq!(schema.fields.get("tags"), Some(&ShreddedFieldType::Null));
}
