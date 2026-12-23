use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

/// Typed relational field value
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum FieldValue {
    /// A UTF-8 string value.
    String(String),
    /// A 64-bit signed integer value.
    Int(i64),
    /// A 64-bit floating point value.
    Float(f64),
    /// A boolean value.
    Bool(bool),
    /// A UTC date-time value (RFC 3339 instant). FIND-652: `jiff::Timestamp`
    /// replaces `chrono::DateTime<Utc>`; serde bytes unchanged (`tsfmt`).
    DateTime(#[serde(serialize_with = "crate::sdk::serialization::tsfmt::ser_ts")] jiff::Timestamp),
    /// A list of UTF-8 string values.
    ListString(Vec<String>),
    /// A list of 64-bit signed integer values.
    ListInt(Vec<i64>),
    /// A list of 64-bit floating point values.
    ListFloat(Vec<f64>),
    /// A list of boolean values.
    ListBool(Vec<bool>),
    /// A list of UTC date-time values (RFC 3339 instants).
    ListDateTime(
        #[serde(serialize_with = "crate::sdk::serialization::tsfmt::ser_ts_vec")]
        Vec<jiff::Timestamp>,
    ),
    /// Absent / null value.
    Null,
    /// Nested string-keyed map (EGO-10). Appended after `Null` so existing
    /// postcard variant indexes never move.
    Map(BTreeMap<String, FieldValue>),
    /// Nested array of arbitrary values (EGO-10). Appended after `Null`.
    Array(Vec<FieldValue>),
}

impl Eq for FieldValue {}

impl Hash for FieldValue {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            FieldValue::String(s) => {
                0u8.hash(state);
                s.hash(state);
            }
            FieldValue::Int(i) => {
                1u8.hash(state);
                i.hash(state);
            }
            FieldValue::Float(f) => {
                2u8.hash(state);
                f.to_bits().hash(state);
            }
            FieldValue::Bool(b) => {
                3u8.hash(state);
                b.hash(state);
            }
            FieldValue::DateTime(dt) => {
                4u8.hash(state);
                dt.as_nanosecond().hash(state);
            }
            FieldValue::ListString(v) => {
                5u8.hash(state);
                v.hash(state);
            }
            FieldValue::ListInt(v) => {
                6u8.hash(state);
                v.hash(state);
            }
            FieldValue::ListFloat(v) => {
                7u8.hash(state);
                for f in v {
                    f.to_bits().hash(state);
                }
            }
            FieldValue::ListBool(v) => {
                8u8.hash(state);
                v.hash(state);
            }
            FieldValue::ListDateTime(v) => {
                9u8.hash(state);
                for dt in v {
                    dt.as_nanosecond().hash(state);
                }
            }
            FieldValue::Null => {
                10u8.hash(state);
            }
            FieldValue::Map(map) => {
                11u8.hash(state);
                for (key, value) in map {
                    key.hash(state);
                    value.hash(state);
                }
            }
            FieldValue::Array(items) => {
                12u8.hash(state);
                items.hash(state);
            }
        }
    }
}

impl FieldValue {
    /// Returns the inner `&str` if this is a `String` variant.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            FieldValue::String(s) => Some(s),
            _ => None,
        }
    }
    /// Returns the inner `i64` if this is an `Int` variant.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            FieldValue::Int(i) => Some(*i),
            _ => None,
        }
    }
    /// Returns the inner `bool` if this is a `Bool` variant.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            FieldValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Returns a list of string representations of the values.
    /// This is used for indexing and cardinality tracking.
    pub fn to_cardinality_keys(&self) -> Vec<String> {
        match self {
            FieldValue::String(s) => vec![s.clone()],
            FieldValue::Int(i) => vec![i.to_string()],
            FieldValue::Float(f) => vec![f.to_string()],
            FieldValue::Bool(b) => vec![b.to_string()],
            FieldValue::DateTime(dt) => vec![crate::sdk::serialization::tsfmt::to_rfc3339(*dt)],
            FieldValue::ListString(vec) => vec.clone(),
            FieldValue::ListInt(vec) => vec.iter().map(|i| i.to_string()).collect(),
            FieldValue::ListFloat(vec) => vec.iter().map(|f| f.to_string()).collect(),
            FieldValue::ListBool(vec) => vec.iter().map(|b| b.to_string()).collect(),
            FieldValue::ListDateTime(vec) => vec
                .iter()
                .map(|dt| crate::sdk::serialization::tsfmt::to_rfc3339(*dt))
                .collect(),
            FieldValue::Null => vec!["null".to_string()],
            // EGO-10: one canonical JSON string per composite (a composite is
            // one value for cardinality purposes, not a list of sub-values).
            FieldValue::Map(_) | FieldValue::Array(_) => {
                vec![serde_json::to_string(self).unwrap_or_else(|_| format!("{self:?}"))]
            }
        }
    }
}

/// Relational fields: ordered key-value map
pub type RelFields = BTreeMap<String, FieldValue>;

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;

    #[test]
    fn test_field_value_as_str() {
        assert_eq!(FieldValue::String("hello".into()).as_str(), Some("hello"));
        assert_eq!(FieldValue::Int(42).as_str(), None);
        assert_eq!(FieldValue::Null.as_str(), None);
    }

    #[test]
    fn test_field_value_as_int() {
        assert_eq!(FieldValue::Int(42).as_int(), Some(42));
        assert_eq!(FieldValue::String("x".into()).as_int(), None);
    }

    #[test]
    fn test_field_value_as_bool() {
        assert_eq!(FieldValue::Bool(true).as_bool(), Some(true));
        assert_eq!(FieldValue::Int(0).as_bool(), None);
    }

    #[test]
    fn test_field_value_cardinality_keys() {
        assert_eq!(
            FieldValue::String("test".into()).to_cardinality_keys(),
            vec!["test"]
        );
        assert_eq!(FieldValue::Int(42).to_cardinality_keys(), vec!["42"]);
        assert_eq!(FieldValue::Float(42.5).to_cardinality_keys(), vec!["42.5"]);
        assert_eq!(FieldValue::Bool(true).to_cardinality_keys(), vec!["true"]);
        assert_eq!(FieldValue::Null.to_cardinality_keys(), vec!["null"]);
        let dt: jiff::Timestamp = "2024-01-01T00:00:00Z".parse().unwrap();
        assert!(FieldValue::DateTime(dt).to_cardinality_keys()[0].contains("2024"));
        assert_eq!(
            FieldValue::ListString(vec!["a".into()]).to_cardinality_keys(),
            vec!["a"]
        );
        assert_eq!(
            FieldValue::ListInt(vec![1, 2]).to_cardinality_keys(),
            vec!["1", "2"]
        );
        assert_eq!(
            FieldValue::ListBool(vec![true]).to_cardinality_keys(),
            vec!["true"]
        );
    }

    #[test]
    fn test_field_value_hash() {
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(FieldValue::Int(42));
        assert!(set.contains(&FieldValue::Int(42)));
        assert!(!set.contains(&FieldValue::Int(43)));
        set.insert(FieldValue::String("hello".into()));
        assert!(set.contains(&FieldValue::String("hello".into())));
        set.insert(FieldValue::Bool(true));
        assert!(set.contains(&FieldValue::Bool(true)));
        set.insert(FieldValue::Null);
        assert!(set.contains(&FieldValue::Null));
    }

    /// EGO-10: the node payload persists `FieldValue` with postcard, so the
    /// same append-only pin as `Value`'s applies: existing indexes never move.
    #[test]
    fn test_field_value_postcard_variant_indexes_are_append_only() {
        assert_eq!(
            postcard::to_stdvec(&FieldValue::Null).expect("encode"),
            vec![10]
        );
        assert_eq!(
            postcard::to_stdvec(&FieldValue::Map(std::collections::BTreeMap::new()))
                .expect("encode"),
            vec![11, 0]
        );
        assert_eq!(
            postcard::to_stdvec(&FieldValue::Array(Vec::new())).expect("encode"),
            vec![12, 0]
        );
        assert!(
            postcard::from_bytes::<FieldValue>(&[13]).is_err(),
            "unknown variant index must be rejected"
        );
    }
}
