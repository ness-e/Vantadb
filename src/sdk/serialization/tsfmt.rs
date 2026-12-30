//! Byte-compatible chrono→jiff RFC 3339 rendering (FIND-652).
//!
//! Moved to `crate::node::tsfmt` so `node` (and `executor` via
//! `node::memory_schema`) carry no dependency on `sdk`. Re-exported here
//! verbatim so `crate::sdk::serialization::tsfmt` and `crate::sdk::tsfmt`
//! remain unchanged.

pub use crate::node::tsfmt::{
    rfc3339_autosi_z, rfc3339_micros_z, rfc3339_millis_z, rfc3339_secs_z, ser_ts, ser_ts_vec,
    to_rfc3339,
};

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use jiff::Timestamp;

    /// Postcard write-path contract: `Value::DateTime` must emit the exact
    /// bytes chrono's `Serialize` produced — variant index `4` (u32 varint),
    /// then `str` = varint len + RFC 3339 AutoSi + `Z` payload. Reading is
    /// covered by `compat_v090` fixtures; this pins the writer.
    #[test]
    fn postcard_datetime_bytes_match_chrono_encoding() {
        let dt: Timestamp = "2024-05-01T12:00:00Z".parse().unwrap();
        let bytes = postcard::to_stdvec(&crate::sdk::Value::DateTime(dt)).unwrap();
        let text = "2024-05-01T12:00:00Z";
        let mut expected = vec![0x04u8, text.len() as u8];
        expected.extend_from_slice(text.as_bytes());
        assert_eq!(bytes, expected);

        // ListDateTime: variant index 9, then vec len + per-element strings.
        let dt2: Timestamp = "2024-05-01T12:00:00.500Z".parse().unwrap();
        let bytes = postcard::to_stdvec(&crate::sdk::Value::ListDateTime(vec![dt, dt2])).unwrap();
        let mut expected = vec![0x09u8, 0x02, text.len() as u8];
        expected.extend_from_slice(text.as_bytes());
        expected.push("2024-05-01T12:00:00.500Z".len() as u8);
        expected.extend_from_slice(b"2024-05-01T12:00:00.500Z");
        assert_eq!(bytes, expected);
    }
}
