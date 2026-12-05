use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

/// Fixed-size header for zero-copy memory mapping.
/// Aligned to 64 bytes for optimal SIMD access and cache line boundary.
/// Uses raw u32 for flags/tier to avoid enums in #[repr(C)].
///
/// Fields ordered to eliminate internal padding: both u128 fields first,
/// then u64, group of u32, u16, u8, then final pad to exactly 64 bytes.
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, PartialEq, IntoBytes, FromBytes, Immutable, KnownLayout)]
pub struct DiskNodeHeader {
    /// Globally unique identifier (Offset 0)
    pub id: u128,
    /// 128-bit fast filter (Offset 16)
    pub bitset: u128,
    /// Where the vector payload starts — **two meanings, decided by the
    /// segment format** (ADR-0057 W3, FIND-545):
    ///
    /// * **Plaintext segment**: a byte address **in the MMap file**
    ///   (`node_offset + 64`, the payload follows this 64-byte header). Read
    ///   it as `mmap[vector_offset..]` —
    ///   `index_port::full_vector_from_bytes` is the zero-copy path for it.
    /// * **Encrypted segment**: an offset **inside the decrypted blob**, fixed
    ///   at 64 (`vfile::ENCRYPTED_PAYLOAD_OFFSET`). The payload lives inside
    ///   the AEAD envelope, so the value is *not* a file address: handing it
    ///   to a function that expects one reads the wrong bytes (bounds-checked,
    ///   no UB, no error).
    ///
    /// Branch on `VectorStoreRef::is_encrypted()` **before** treating the field
    /// as an address; read the header with `File::try_read_header` (which
    /// reports a decode failure with its cause) instead of parsing the mapping
    /// yourself — the header call does **not** disambiguate the field, it only
    /// tells you whether the header could be read at all.
    pub vector_offset: u64,
    /// Confidence score (Offset 40)
    pub confidence_score: f32,
    /// Importance score (Offset 44)
    pub importance: f32,
    /// Length of the relational metadata block (Offset 48)
    pub relational_len: u32,
    /// Number of elements in the vector (Offset 52). Semantics per
    /// `NodeFlags::VECTOR_KIND_*` (ADR-032): FULL=N f32, BINARY=M u64,
    /// TURBO=K u8, SQ8=N i8 (scale tail +4B not counted), NONE=0.
    /// Legacy files with kind=0 and len>0 are FULL.
    pub vector_len: u32,
    /// Status flags (Offset 56)
    pub flags: u32,
    /// Number of outgoing edges (Offset 60)
    pub edge_count: u16,
    /// Storage tier: Hot (0) or Cold (1) (Offset 62)
    pub tier: u8,
    /// Explicit padding to reach exactly 64 bytes (Offset 63)
    pub _pad: [u8; 1],
}

impl DiskNodeHeader {
    /// Create a new header with default values for the given node ID.
    pub fn new(id: u128) -> Self {
        Self {
            id,
            bitset: 0,
            vector_offset: 0,
            confidence_score: 0.5,
            importance: 0.1,
            relational_len: 0,
            vector_len: 0,
            flags: 0,
            edge_count: 0,
            tier: 0,
            _pad: [0; 1],
        }
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;

    #[test]
    fn test_disk_node_header_new() {
        let header = DiskNodeHeader::new(999);
        assert_eq!(header.id, 999);
        assert_eq!(header.bitset, 0);
        assert_eq!(header.vector_offset, 0);
        assert!((header.confidence_score - 0.5).abs() < f32::EPSILON);
        assert!((header.importance - 0.1).abs() < f32::EPSILON);
        assert_eq!(header.relational_len, 0);
        assert_eq!(header.vector_len, 0);
        assert_eq!(header.flags, 0);
        assert_eq!(header.edge_count, 0);
        assert_eq!(header.tier, 0);
    }
}
