// ponytail: fixed-size buffer writes + AtomicU64 bit packing invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::io::Write;
use std::sync::atomic::Ordering;
use tracing::warn;

use rand::SeedableRng;

use crate::index::graph::{
    self, CPIndex, HnswNode, IndexBackend, IvfSnapshot, NeighborVec, ScannSnapshot,
    VECTOR_INDEX_COMPACT_SCHEMA, VECTOR_INDEX_VERSION,
};
use crate::index::ivf::IvfIndex;
use crate::node::{DistanceMetric, FilterBitset, VectorRepresentations};

impl CPIndex {
    pub fn serialize_to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(self.nodes.len() * 256 + 128);
        // INVARIANT (B2b, cat. (b)): `Write` on a `Vec` is infallible.
        self.serialize_to_writer(&mut buf)
            .expect("Vec::write cannot fail");
        buf
    }

    pub fn serialize_to_writer(&self, w: &mut impl Write) -> std::io::Result<()> {
        let header = crate::binary_header::Header::new(
            *b"VNDX",
            VECTOR_INDEX_VERSION,
            VECTOR_INDEX_COMPACT_SCHEMA,
        );
        w.write_all(&header.serialize())?;
        self.serialize_payload_with_schema(
            w,
            crate::binary_header::Header::SIZE,
            VECTOR_INDEX_COMPACT_SCHEMA,
        )
    }

    /// Serialize the **payload** of the image — everything after the 16-byte
    /// cleartext header (legacy `schema_version = 0`).
    #[allow(dead_code)]
    pub(crate) fn serialize_payload(
        &self,
        w: &mut impl Write,
        start_pos: usize,
    ) -> std::io::Result<()> {
        self.serialize_payload_with_schema(w, start_pos, 0)
    }

    /// Serialize the payload using the requested `schema_version`:
    /// - `0`: legacy inline 16-byte `u128` neighbor IDs.
    /// - `1`: compact CSR block with 4-byte `u32` slot indices (U-29).
    pub(crate) fn serialize_payload_with_schema(
        &self,
        w: &mut impl Write,
        start_pos: usize,
        schema_version: u16,
    ) -> std::io::Result<()> {
        let mut pos = start_pos;

        let max_layer_bytes = (self.max_layer.load(Ordering::Acquire) as u64).to_le_bytes();
        w.write_all(&max_layer_bytes)?;
        pos += max_layer_bytes.len();

        for val in [
            (self.config.m as u64).to_le_bytes(),
            (self.config.m_max0 as u64).to_le_bytes(),
            (self.config.ef_construction as u64).to_le_bytes(),
            (self.config.ef_search as u64).to_le_bytes(),
            self.config.ml.to_le_bytes(),
        ] {
            w.write_all(&val)?;
            pos += val.len();
        }

        let metric_byte: u8 = match self.config.distance_metric {
            DistanceMetric::Cosine => 0,
            DistanceMetric::Euclidean => 1,
            DistanceMetric::SparseDot => 2,
        };
        w.write_all(&[metric_byte])?;
        pos += 1;

        match self.config.flat_threshold {
            Some(t) => {
                w.write_all(&[1])?;
                w.write_all(&(t as u64).to_le_bytes())?;
                pos += 9;
            }
            None => {
                w.write_all(&[0])?;
                pos += 1;
            }
        }

        // v8: index_type (version >= 8)
        let index_type_byte: u8 = match self.config.index_type {
            crate::index::IndexType::Ivf => 1,
            _ => 0,
        };
        w.write_all(&[index_type_byte])?;
        pos += 1;

        match self.get_entry_point() {
            Some(ep) => {
                w.write_all(&[1])?;
                w.write_all(&ep.to_le_bytes())?;
                pos += 17;
            }
            None => {
                w.write_all(&[0])?;
                w.write_all(&0u128.to_le_bytes())?;
                pos += 17;
            }
        }

        let node_count = self.nodes.len() as u64;
        let nc = node_count.to_le_bytes();
        w.write_all(&nc)?;
        pos += nc.len();

        // Build lookup map once (O(N)) — not per-node.
        let neighbor_map: std::collections::HashMap<u128, Vec<NeighborVec>> =
            self.neighbor_index.collect_all().into_iter().collect();
        let use_compact_csr = schema_version >= VECTOR_INDEX_COMPACT_SCHEMA;
        let ordered_ids = self.serialization_order();
        let mut written_ids: Vec<u128> = if use_compact_csr {
            Vec::with_capacity(ordered_ids.len())
        } else {
            Vec::new()
        };

        for node_id in ordered_ids {
            let Some(node) = self.nodes.get(&node_id) else {
                continue;
            };
            if use_compact_csr {
                written_ids.push(node.id);
            }
            let id_bytes = node.id.to_le_bytes();
            w.write_all(&id_bytes)?;
            pos += id_bytes.len();

            let bs = node.bitset.to_bytes();
            w.write_all(&bs)?;
            pos += bs.len();

            let so = node.storage_offset.to_le_bytes();
            w.write_all(&so)?;
            pos += so.len();

            match &node.vec_data {
                VectorRepresentations::Full(f) => {
                    w.write_all(&[1])?;
                    w.write_all(&(f.len() as u64).to_le_bytes())?;
                    pos += 9;
                    let padding = (4 - (pos % 4)) % 4;
                    if padding > 0 {
                        w.write_all(&[0u8; 4][..padding])?;
                        pos += padding;
                    }
                    for &val in f {
                        let b = val.to_le_bytes();
                        w.write_all(&b)?;
                        pos += b.len();
                    }
                }
                VectorRepresentations::MmapFull(_) => {
                    // `as_f32_slice` reinterprets `u8*` → `&[f32]` safely via
                    // `align_to` (REVIEW-15); `None` (misaligned, invalid len,
                    // or None mmap) → InvalidData, matching the old checks,
                    // instead of a raw `from_raw_parts` cast (UB).
                    let Some(slice) = node.vec_data.as_f32_slice() else {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "MmapFull invalid len in serialize",
                        ));
                    };
                    w.write_all(&[1])?;
                    w.write_all(&(slice.len() as u64).to_le_bytes())?;
                    pos += 9;
                    let padding = (4 - (pos % 4)) % 4;
                    if padding > 0 {
                        w.write_all(&[0u8; 4][..padding])?;
                        pos += padding;
                    }
                    for &val in slice {
                        let b = val.to_le_bytes();
                        w.write_all(&b)?;
                        pos += b.len();
                    }
                }
                VectorRepresentations::Binary(b) => {
                    w.write_all(&[2])?;
                    w.write_all(&(b.len() as u64).to_le_bytes())?;
                    pos += 9;
                    for &val in b {
                        let b2 = val.to_le_bytes();
                        w.write_all(&b2)?;
                        pos += b2.len();
                    }
                }
                VectorRepresentations::Turbo(t) => {
                    w.write_all(&[3])?;
                    w.write_all(&(t.len() as u64).to_le_bytes())?;
                    pos += 9;
                    w.write_all(t)?;
                    pos += t.len();
                }
                VectorRepresentations::SQ8(d, scale) => {
                    w.write_all(&[4])?;
                    w.write_all(&(d.len() as u64).to_le_bytes())?;
                    pos += 9;
                    for &v in d {
                        w.write_all(&[v as u8])?;
                        pos += 1;
                    }
                    let sb = scale.to_le_bytes();
                    w.write_all(&sb)?;
                    pos += sb.len();
                }
                VectorRepresentations::None => {
                    w.write_all(&[0])?;
                    w.write_all(&0u64.to_le_bytes())?;
                    pos += 9;
                }
            }

            if !use_compact_csr {
                if let Some(layers) = neighbor_map.get(&node.id) {
                    let layer_count = layers.len() as u64;
                    let lc = layer_count.to_le_bytes();
                    w.write_all(&lc)?;
                    pos += lc.len();
                    for layer in layers {
                        let neighbor_count = layer.len() as u64;
                        let nc = neighbor_count.to_le_bytes();
                        w.write_all(&nc)?;
                        pos += nc.len();
                        for &nid in layer {
                            let nidb = nid.to_le_bytes();
                            w.write_all(&nidb)?;
                            pos += nidb.len();
                        }
                    }
                }
            }
        }

        // U-29: compact CSR/u32 adjacency block (schema_version >= 1).
        // Omitted when no nodes were written so empty images preserve exact
        // legacy tail offsets.
        if use_compact_csr && !written_ids.is_empty() {
            let slot_count = u32::try_from(written_ids.len()).map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "node count exceeds u32::MAX for compact CSR format",
                )
            })?;
            let mut id_to_slot: std::collections::HashMap<u128, u32> =
                std::collections::HashMap::with_capacity(written_ids.len());
            for (idx, &id) in written_ids.iter().enumerate() {
                id_to_slot.insert(id, idx as u32);
            }

            w.write_all(&slot_count.to_le_bytes())?;

            let mut layer_degrees: Vec<u32> = Vec::new();
            let mut edges: Vec<u32> = Vec::new();
            let mut overflow: Vec<(u64, u128)> = Vec::new();
            for &id in &written_ids {
                if let Some(layers) = neighbor_map.get(&id) {
                    let lc = u16::try_from(layers.len()).map_err(|_| {
                        std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "layer count exceeds u16::MAX for compact CSR format",
                        )
                    })?;
                    w.write_all(&lc.to_le_bytes())?;
                    for layer in layers {
                        let deg = u32::try_from(layer.len()).map_err(|_| {
                            std::io::Error::new(
                                std::io::ErrorKind::InvalidData,
                                "neighbor degree exceeds u32::MAX for compact CSR format",
                            )
                        })?;
                        layer_degrees.push(deg);
                        for &nid in layer {
                            match id_to_slot.get(&nid) {
                                Some(&slot) => edges.push(slot),
                                None => {
                                    overflow.push((edges.len() as u64, nid));
                                    edges.push(u32::MAX);
                                }
                            }
                        }
                    }
                } else {
                    w.write_all(&0u16.to_le_bytes())?;
                }
            }

            w.write_all(&(layer_degrees.len() as u64).to_le_bytes())?;
            for deg in layer_degrees {
                w.write_all(&deg.to_le_bytes())?;
            }
            w.write_all(&(edges.len() as u64).to_le_bytes())?;
            for slot in edges {
                w.write_all(&slot.to_le_bytes())?;
            }
            let overflow_count = u32::try_from(overflow.len()).map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "CSR overflow table exceeds u32::MAX",
                )
            })?;
            w.write_all(&overflow_count.to_le_bytes())?;
            for (edge_idx, raw_id) in overflow {
                w.write_all(&edge_idx.to_le_bytes())?;
                w.write_all(&raw_id.to_le_bytes())?;
            }
        }

        // v8: optional IVF index data (version >= 8)
        {
            // FIND-1046: read the published snapshot lock-free.
            let snapshot = self.ivf_index.load_full();
            match snapshot.index.as_ref() {
                Some(ivf) => {
                    w.write_all(&[1])?;
                    let ivf_bytes = ivf.serialize_to_bytes();
                    let len = ivf_bytes.len() as u64;
                    w.write_all(&len.to_le_bytes())?;
                    w.write_all(&ivf_bytes)?;
                }
                None => {
                    w.write_all(&[0])?;
                }
            }
        }

        // FIND-494: persisted vector dimension (trailing `u64`, no header
        // version bump — a trailing field is invisible to older readers,
        // which parse the same prefix and stop, and absent-field v8 images
        // are healed from the parsed node dimensions at load).
        // Written from the cached atomic as-is: `vector_dimension()` is NOT
        // called here, so the O(N) sweep is not moved into the flush. An
        // atomic still at 0 (legacy-loaded index flushed before any
        // put/search populated it) persists 0 — the loader's parse-time
        // capture restores the real dimension on the next open regardless.
        let cached_dim = self.vector_dim.load(Ordering::Relaxed) as u64;
        w.write_all(&cached_dim.to_le_bytes())?;

        Ok(())
    }

    /// The **payload** of the image as bytes — everything after the 16-byte
    /// cleartext header.
    ///
    /// This is the plaintext the encrypted image (v9) seals into its single
    /// AEAD envelope (ADR-0057 W5).
    #[cfg(feature = "encryption")]
    pub(crate) fn serialize_payload_to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(self.nodes.len() * 128 + 128);
        // INVARIANT (B2b, cat. (b)): `Write` on a `Vec` is infallible.
        self.serialize_payload_with_schema(
            &mut buf,
            crate::binary_header::Header::SIZE,
            VECTOR_INDEX_COMPACT_SCHEMA,
        )
        .expect("Vec::write cannot fail");
        buf
    }

    /// Deserialize a CPIndex from raw bytes.
    ///
    /// The deserialized structures are always owned (`postcard::from_bytes`
    /// copies every Vec/DashMap out of `data`), so there is no zero-copy path —
    /// `force_copy` is a legacy no-op kept for call-site compatibility
    /// (PERF-09). The mmap path benefits only from skipping `std::fs::read`;
    /// the parsed index itself is owned memory either way.
    pub fn deserialize_from_bytes(data: &[u8], _force_copy: bool) -> std::io::Result<Self> {
        use std::io::{Error, ErrorKind};

        if data.len() < crate::binary_header::Header::SIZE + 8 {
            return Err(Error::new(ErrorKind::InvalidData, "Index file too small"));
        }

        let header = match crate::binary_header::Header::deserialize(
            &data[..crate::binary_header::Header::SIZE],
        ) {
            Ok(h) => h,
            Err(e) => {
                return Err(Error::new(
                    ErrorKind::InvalidData,
                    format!("Failed to parse binary header: {:?}", e),
                ))
            }
        };

        if header.magic != *b"VNDX" {
            return Err(Error::new(
                ErrorKind::InvalidData,
                format!("Index format mismatch: magic {:?}", header.magic),
            ));
        }
        if header.format_version == crate::index::graph::VECTOR_INDEX_ENCRYPTED_VERSION {
            // The encrypted image carries its payload inside an AEAD
            // envelope: it must be opened with the encryption context, not
            // parsed as a plaintext file (ADR-0057 W5).
            return Err(Error::new(
                ErrorKind::InvalidData,
                format!(
                    "Index image is encrypted (format v{}): it must be \
                     decrypted before it can be parsed",
                    header.format_version
                ),
            ));
        }
        if let Err(e) = header.validate_compat(
            *b"VNDX",
            crate::index::graph::VECTOR_INDEX_MAX_READABLE_VERSION,
            "Index format mismatch",
        ) {
            return Err(Error::new(ErrorKind::InvalidData, format!("{}", e)));
        }

        Self::deserialize_payload_with_schema(
            &data[crate::binary_header::Header::SIZE..],
            header.format_version,
            header.schema_version,
        )
    }

    /// Deserialize the **payload** of a legacy (`schema_version = 0`) image.
    #[allow(dead_code)]
    pub(crate) fn deserialize_payload(data: &[u8], version: u16) -> std::io::Result<Self> {
        Self::deserialize_payload_with_schema(data, version, 0)
    }

    /// Deserialize the **payload** of an image — the bytes after the 16-byte
    /// cleartext header — honoring `schema_version` (`0` = legacy 16B `u128`
    /// neighbors, `1` = compact CSR/`u32` slot adjacency block).
    pub(crate) fn deserialize_payload_with_schema(
        data: &[u8],
        version: u16,
        schema_version: u16,
    ) -> std::io::Result<Self> {
        use std::io::{Error, ErrorKind};

        if schema_version > VECTOR_INDEX_COMPACT_SCHEMA {
            return Err(Error::new(
                ErrorKind::InvalidData,
                format!(
                    "Unsupported VNDX schema_version {schema_version} (max {VECTOR_INDEX_COMPACT_SCHEMA})"
                ),
            ));
        }
        let use_compact_csr = schema_version >= VECTOR_INDEX_COMPACT_SCHEMA;

        use crate::index::graph::{HnswConfig, ENTRY_POINT_NONE};
        use dashmap::DashMap;
        use portable_atomic::AtomicU128;

        use std::sync::atomic::{AtomicU64, AtomicUsize};

        let version = version as u32;

        #[inline]
        fn take_bytes<'a>(
            data: &'a [u8],
            pos: &mut usize,
            n: usize,
            field: &str,
        ) -> std::io::Result<&'a [u8]> {
            if *pos > data.len() || n > data.len() - *pos {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    format!("Truncated {field}"),
                ));
            }
            let slice = &data[*pos..*pos + n];
            *pos += n;
            Ok(slice)
        }

        #[inline]
        fn read_le_u128(data: &[u8], pos: &mut usize, field: &str) -> std::io::Result<u128> {
            let bytes = take_bytes(data, pos, 16, field)?;
            Ok(u128::from_le_bytes(bytes.try_into().map_err(|e| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("failed to parse {field} as u128: {e}"),
                )
            })?))
        }

        #[inline]
        fn read_le_u64(data: &[u8], pos: &mut usize, field: &str) -> std::io::Result<u64> {
            let bytes = take_bytes(data, pos, 8, field)?;
            Ok(u64::from_le_bytes(bytes.try_into().map_err(|e| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("failed to parse {field} as u64: {e}"),
                )
            })?))
        }

        #[inline]
        fn read_le_f64(data: &[u8], pos: &mut usize, field: &str) -> std::io::Result<f64> {
            let bytes = take_bytes(data, pos, 8, field)?;
            Ok(f64::from_le_bytes(bytes.try_into().map_err(|e| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("failed to parse {field} as f64: {e}"),
                )
            })?))
        }

        if data.len() < 8 {
            return Err(Error::new(
                ErrorKind::InvalidData,
                "Index payload too small",
            ));
        }

        // The payload starts at byte 16 of the file. 16 is a multiple of 4,
        // so the 4-byte alignment of the `f32` payloads is the same whether
        // the payload is read from the file or from a decrypted envelope.
        let mut pos = 0;

        let max_layer = read_le_u64(data, &mut pos, "max_layer")? as usize;

        let mut config = HnswConfig::default();
        if version >= 2 {
            config.m = read_le_u64(data, &mut pos, "config.m")? as usize;
            config.m_max0 = read_le_u64(data, &mut pos, "config.m_max0")? as usize;
            config.ef_construction =
                read_le_u64(data, &mut pos, "config.ef_construction")? as usize;
            config.ef_search = read_le_u64(data, &mut pos, "config.ef_search")? as usize;
            config.ml = read_le_f64(data, &mut pos, "config.ml")?;
        }
        if version >= 3 && pos < data.len() {
            config.distance_metric = match take_bytes(data, &mut pos, 1, "distance_metric")?[0] {
                1 => DistanceMetric::Euclidean,
                2 => DistanceMetric::SparseDot,
                _ => DistanceMetric::Cosine,
            };
        }
        if version >= 7 && pos < data.len() {
            let ft_exists = take_bytes(data, &mut pos, 1, "flat_threshold_exists")?[0];
            if ft_exists == 1 {
                config.flat_threshold =
                    Some(read_le_u64(data, &mut pos, "flat_threshold")? as usize);
            } else {
                config.flat_threshold = None;
            }
        }
        // v8: index_type
        if version >= 8 && pos < data.len() {
            let it_byte = take_bytes(data, &mut pos, 1, "index_type")?[0];
            config.index_type = match it_byte {
                1 => crate::index::IndexType::Ivf,
                _ => crate::index::IndexType::Hnsw,
            };
        }

        let ep_exists = take_bytes(data, &mut pos, 1, "ep_exists")?[0];
        let ep_id = read_le_u128(data, &mut pos, "ep_id")?;
        let entry_point = if ep_exists == 1 { Some(ep_id) } else { None };

        let node_count = read_le_u64(data, &mut pos, "node_count")? as usize;

        // Compact v1 omits the 8-byte inline `layer_count` per node and writes
        // a 2-byte `csr_layer_count` instead: 39B vs 45B minimum per node.
        let min_bytes_per_node: usize = if use_compact_csr {
            16 + 4 + 8 + 1 + 8 + 2
        } else {
            16 + 4 + 8 + 1 + 8 + 8
        };
        let remaining = data.len().saturating_sub(pos);
        if node_count > remaining / min_bytes_per_node {
            return Err(Error::new(
                ErrorKind::InvalidData,
                format!(
                    "node_count ({node_count}) exceeds plausible limit for {remaining} remaining bytes",
                ),
            ));
        }

        let mut derived_dim: Option<usize> = None;
        let nodes: DashMap<u128, HnswNode> = DashMap::with_capacity(node_count);
        let mut parsed_ids: Vec<u128> = if use_compact_csr {
            Vec::with_capacity(node_count)
        } else {
            Vec::new()
        };
        let mut neighbors_data: std::collections::HashMap<u128, Vec<NeighborVec>> =
            std::collections::HashMap::with_capacity(node_count);

        for _ in 0..node_count {
            let id = read_le_u128(data, &mut pos, "node id")?;

            let (bitset, consumed) = FilterBitset::from_bytes(&data[pos..])?;
            pos += consumed;

            let storage_offset = read_le_u64(data, &mut pos, "storage_offset")?;

            let vec_type = take_bytes(data, &mut pos, 1, "vec_type")?[0];

            let vec_len = read_le_u64(data, &mut pos, "vec_len")? as usize;

            let vec_data = match vec_type {
                1 => {
                    let byte_len = vec_len.checked_mul(4).ok_or_else(|| {
                        Error::new(ErrorKind::InvalidData, "vec_len overflow (f32)")
                    })?;
                    if version >= 4 {
                        let padding = (4 - (pos % 4)) % 4;
                        pos += padding;
                    }
                    let vec_bytes = take_bytes(data, &mut pos, byte_len, "f32 vec")?;
                    let v = match bytemuck::try_cast_slice::<u8, f32>(vec_bytes) {
                        Ok(slice) => slice.to_vec(),
                        Err(_) => vec_bytes
                            // INVARIANT (B2b, cat. (b)): `chunks_exact(4)`
                            // yields exactly-4-byte chunks, so `try_into` to
                            // `[u8; 4]` is infallible by construction.
                            .chunks_exact(4)
                            .map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap()))
                            .collect(),
                    };
                    VectorRepresentations::Full(v)
                }
                2 => {
                    let byte_len = vec_len.checked_mul(8).ok_or_else(|| {
                        Error::new(ErrorKind::InvalidData, "vec_len overflow (binary)")
                    })?;
                    let vec_bytes = take_bytes(data, &mut pos, byte_len, "binary vec")?;
                    let mut v = Vec::with_capacity(vec_len);
                    for i in 0..vec_len {
                        let start = i * 8;
                        v.push(u64::from_le_bytes(
                            vec_bytes[start..start + 8].try_into().map_err(|e| {
                                std::io::Error::new(
                                    std::io::ErrorKind::InvalidData,
                                    format!(
                                        "binary vec chunk at byte {start} expected 8 bytes: {e}"
                                    ),
                                )
                            })?,
                        ));
                    }
                    VectorRepresentations::Binary(v.into_boxed_slice())
                }
                3 => {
                    let vec_bytes = take_bytes(data, &mut pos, vec_len, "turbo vec")?;
                    VectorRepresentations::Turbo(vec_bytes.to_vec().into_boxed_slice())
                }
                4 => {
                    let sq8_bytes = take_bytes(data, &mut pos, vec_len, "sq8 vec")?;
                    let sq8_data: Vec<i8> = sq8_bytes.iter().map(|&b| b as i8).collect();
                    let scale_bytes = take_bytes(data, &mut pos, 4, "sq8 scale")?;
                    let scale = f32::from_le_bytes(scale_bytes.try_into().map_err(|e| {
                        Error::new(ErrorKind::InvalidData, format!("sq8 scale: {e}"))
                    })?);
                    VectorRepresentations::SQ8(sq8_data.into_boxed_slice(), scale)
                }
                _ => VectorRepresentations::None,
            };

            if use_compact_csr {
                parsed_ids.push(id);
            } else {
                let layer_count = read_le_u64(data, &mut pos, "layer_count")? as usize;
                let layer_remaining = data.len().saturating_sub(pos);
                if layer_count > layer_remaining / 8 {
                    return Err(Error::new(
                        ErrorKind::InvalidData,
                        format!("layer_count ({layer_count}) exceeds remaining data"),
                    ));
                }

                let mut layers = Vec::with_capacity(layer_count);
                for _ in 0..layer_count {
                    let neighbor_count = read_le_u64(data, &mut pos, "neighbor_count")? as usize;

                    let byte_len = neighbor_count.checked_mul(16).ok_or_else(|| {
                        Error::new(ErrorKind::InvalidData, "neighbor_count overflow")
                    })?;
                    let nbr_bytes = take_bytes(data, &mut pos, byte_len, "neighbor ids")?;
                    let mut layer_neighbors = NeighborVec::with_capacity(neighbor_count);
                    for i in 0..neighbor_count {
                        let start = i * 16;
                        layer_neighbors.push(u128::from_le_bytes(
                            nbr_bytes[start..start + 16].try_into().map_err(|e| {
                                std::io::Error::new(
                                    std::io::ErrorKind::InvalidData,
                                    format!("neighbor id at byte {start} expected 16 bytes: {e}"),
                                )
                            })?,
                        ));
                    }
                    layers.push(layer_neighbors);
                }
                neighbors_data.insert(id, layers);
            }

            // FIND-494: capture the first parsed dimension for free (no
            // extra pass) — ground truth to validate the persisted field
            // against and to heal legacy images without the field.
            if derived_dim.is_none() {
                let d = vec_data.dimensions();
                if d > 0 {
                    derived_dim = Some(d);
                }
            }

            let (inv_cached_norm, norm_sq) =
                graph::cached_norms_for_metric(config.distance_metric, &vec_data);
            // Pre-allocate inline neighbor_lists — populated after neighbor_index build.
            let num_layers = neighbors_data.get(&id).map(|l| l.len()).unwrap_or(0);
            let neighbor_lists = vec![NeighborVec::new(); num_layers];
            nodes.insert(
                id,
                HnswNode {
                    id,
                    bitset,
                    vec_data,
                    storage_offset,
                    inv_cached_norm,
                    norm_sq,
                    flags: 0,
                    neighbor_lists,
                },
            );
        }

        // U-29: read compact CSR/u32 adjacency block when schema_version >= 1.
        if use_compact_csr && !parsed_ids.is_empty() {
            let slot_bytes = take_bytes(data, &mut pos, 4, "csr_slot_count")?;
            let slot_count =
                u32::from_le_bytes(slot_bytes.try_into().map_err(|e| {
                    Error::new(ErrorKind::InvalidData, format!("csr_slot_count: {e}"))
                })?) as usize;
            if slot_count != parsed_ids.len() {
                return Err(Error::new(
                    ErrorKind::InvalidData,
                    format!(
                        "csr_slot_count ({slot_count}) != parsed node_count ({})",
                        parsed_ids.len()
                    ),
                ));
            }

            let lc_bytes = take_bytes(
                data,
                &mut pos,
                slot_count.checked_mul(2).ok_or_else(|| {
                    Error::new(ErrorKind::InvalidData, "csr_layer_counts overflow")
                })?,
                "csr_layer_counts",
            )?;
            let mut layer_counts: Vec<usize> = Vec::with_capacity(slot_count);
            let mut sum_layers: usize = 0;
            for i in 0..slot_count {
                let lc = u16::from_le_bytes([lc_bytes[i * 2], lc_bytes[i * 2 + 1]]) as usize;
                layer_counts.push(lc);
                sum_layers = sum_layers
                    .checked_add(lc)
                    .ok_or_else(|| Error::new(ErrorKind::InvalidData, "csr sum_layers overflow"))?;
            }

            let total_layers = read_le_u64(data, &mut pos, "csr_total_layers")? as usize;
            if total_layers != sum_layers {
                return Err(Error::new(
                    ErrorKind::InvalidData,
                    format!(
                        "csr_total_layers ({total_layers}) != sum of layer_counts ({sum_layers})"
                    ),
                ));
            }

            let deg_byte_len = total_layers
                .checked_mul(4)
                .ok_or_else(|| Error::new(ErrorKind::InvalidData, "csr_degrees overflow"))?;
            let deg_bytes = take_bytes(data, &mut pos, deg_byte_len, "csr_degrees")?;
            let mut layer_degrees: Vec<usize> = Vec::with_capacity(total_layers);
            let mut sum_edges: usize = 0;
            for i in 0..total_layers {
                let start = i * 4;
                let deg =
                    u32::from_le_bytes(deg_bytes[start..start + 4].try_into().map_err(|e| {
                        Error::new(ErrorKind::InvalidData, format!("csr_degree: {e}"))
                    })?) as usize;
                layer_degrees.push(deg);
                sum_edges = sum_edges
                    .checked_add(deg)
                    .ok_or_else(|| Error::new(ErrorKind::InvalidData, "csr sum_edges overflow"))?;
            }

            let edge_count = read_le_u64(data, &mut pos, "csr_edge_count")? as usize;
            if edge_count != sum_edges {
                return Err(Error::new(
                    ErrorKind::InvalidData,
                    format!("csr_edge_count ({edge_count}) != sum of degrees ({sum_edges})"),
                ));
            }

            let edge_byte_len = edge_count
                .checked_mul(4)
                .ok_or_else(|| Error::new(ErrorKind::InvalidData, "csr_edges overflow"))?;
            let edge_bytes = take_bytes(data, &mut pos, edge_byte_len, "csr_edges")?;
            let mut edges: Vec<u32> = Vec::with_capacity(edge_count);
            for i in 0..edge_count {
                let start = i * 4;
                edges.push(u32::from_le_bytes(
                    edge_bytes[start..start + 4].try_into().map_err(|e| {
                        Error::new(ErrorKind::InvalidData, format!("csr_edge: {e}"))
                    })?,
                ));
            }

            let ov_bytes = take_bytes(data, &mut pos, 4, "csr_overflow_count")?;
            let overflow_count = u32::from_le_bytes(ov_bytes.try_into().map_err(|e| {
                Error::new(ErrorKind::InvalidData, format!("csr_overflow_count: {e}"))
            })?) as usize;
            if overflow_count > edge_count {
                return Err(Error::new(
                    ErrorKind::InvalidData,
                    format!(
                        "csr_overflow_count ({overflow_count}) exceeds edge_count ({edge_count})"
                    ),
                ));
            }
            let ov_byte_len = overflow_count
                .checked_mul(24)
                .ok_or_else(|| Error::new(ErrorKind::InvalidData, "csr_overflow overflow"))?;
            let ov_remaining = data.len().saturating_sub(pos);
            if ov_byte_len > ov_remaining {
                return Err(Error::new(
                    ErrorKind::UnexpectedEof,
                    format!(
                        "Truncated csr_overflow entries: need {ov_byte_len} bytes, have {ov_remaining}"
                    ),
                ));
            }
            let mut overflow_map: std::collections::HashMap<usize, u128> =
                std::collections::HashMap::with_capacity(overflow_count);
            for _ in 0..overflow_count {
                let idx = read_le_u64(data, &mut pos, "csr_overflow_idx")? as usize;
                let raw_id = read_le_u128(data, &mut pos, "csr_overflow_id")?;
                if idx >= edge_count {
                    return Err(Error::new(
                        ErrorKind::InvalidData,
                        format!("csr_overflow_idx ({idx}) out of bounds (edge_count={edge_count})"),
                    ));
                }
                if overflow_map.insert(idx, raw_id).is_some() {
                    return Err(Error::new(
                        ErrorKind::InvalidData,
                        format!("duplicate csr_overflow_idx ({idx})"),
                    ));
                }
            }

            let mut deg_cursor = 0usize;
            let mut edge_cursor = 0usize;
            for (slot_idx, &node_id) in parsed_ids.iter().enumerate() {
                let lc = layer_counts[slot_idx];
                let mut layers = Vec::with_capacity(lc);
                for _ in 0..lc {
                    let deg = layer_degrees[deg_cursor];
                    deg_cursor += 1;
                    let mut layer_neighbors = NeighborVec::with_capacity(deg);
                    for _ in 0..deg {
                        let edge_slot = edges[edge_cursor];
                        let nid = if edge_slot == u32::MAX {
                            *overflow_map.get(&edge_cursor).ok_or_else(|| {
                                Error::new(
                                    ErrorKind::InvalidData,
                                    format!("missing CSR overflow entry for edge {edge_cursor}"),
                                )
                            })?
                        } else {
                            *parsed_ids.get(edge_slot as usize).ok_or_else(|| {
                                Error::new(
                                    ErrorKind::InvalidData,
                                    format!("CSR neighbor slot {edge_slot} out of bounds"),
                                )
                            })?
                        };
                        edge_cursor += 1;
                        layer_neighbors.push(nid);
                    }
                    layers.push(layer_neighbors);
                }
                neighbors_data.insert(node_id, layers);
            }
        }

        // v8: deserialize optional IVF index data (version >= 8)
        // FIND-1046: publish as one snapshot whose built_at matches the
        // restored node set (the AUDREP-09 rule), in a single Arc.
        let ivf_snapshot = if version >= 8 && pos < data.len() {
            let ivf_present = take_bytes(data, &mut pos, 1, "ivf_present")?[0];
            if ivf_present == 1 {
                let ivf_len = read_le_u64(data, &mut pos, "ivf_len")? as usize;
                let ivf_bytes = take_bytes(data, &mut pos, ivf_len, "ivf_data")?;
                match IvfIndex::deserialize_from_bytes(ivf_bytes) {
                    Some(ivf) => IvfSnapshot {
                        index: Some(ivf),
                        built_at_node_count: nodes.len(),
                    },
                    None => {
                        warn!("Failed to deserialize IVF index data, will rebuild on first search");
                        IvfSnapshot::empty()
                    }
                }
            } else {
                IvfSnapshot::empty()
            }
        } else {
            IvfSnapshot::empty()
        };

        // FIND-494: persisted vector dimension (trailing `u64` after the IVF
        // block). Absent on pre-FIND-494 v8 images (`remaining < 8`).
        //
        // The persisted value is NOT trusted blindly when the nodes carry
        // ground truth: the VNDX header has no checksum, so a torn trailing
        // field disagreeing with `derived_dim` (the first dimension seen
        // while parsing the nodes, captured at zero extra cost) is discarded
        // in favour of the parsed value — corruption degrades to derivation,
        // never to bricking an intact index.
        //
        // The field is load-bearing in exactly one case: nodes exist but
        // none carries a vector (`derived_dim == None`, e.g. every vector
        // later updated to `None` — the atomic survives that via
        // `validate_node`). There the persisted dimension is the only
        // record of the established dimension and is restored as-is.
        // ponytail: a corrupt field in that narrow case sets a wrong
        // dimension until the index is emptied (FIND-411 reset); accepted —
        // no ground truth exists to contradict it.
        //
        // Empty restored index → always 0 (FIND-411: an emptied base adopts
        // a new dimension, never pinned by a stale field).
        let persisted_dim: usize = if data.len().saturating_sub(pos) >= 8 {
            read_le_u64(data, &mut pos, "vector_dim")? as usize
        } else {
            0
        };
        let restored_dim = match derived_dim {
            Some(d) => d,
            None if !nodes.is_empty() => persisted_dim,
            None => 0,
        };

        // Build neighbor_index from the deserialized neighbors data,
        // and populate inline neighbor_lists in each node.
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        for (nid, layers) in &neighbors_data {
            neighbor_index.allocate(*nid, layers.len());
            for (layer_idx, layer_neighbors) in layers.iter().enumerate() {
                neighbor_index.set_neighbors(*nid, layer_idx, layer_neighbors.clone());
            }
            // Populate inline neighbor cache (used by search_layer hot path).
            if let Some(mut node_ref) = nodes.get_mut(nid) {
                node_ref.neighbor_lists = layers.clone();
            }
        }

        let node_count = nodes.len() as u64;
        Ok(Self {
            nodes,
            neighbor_index,
            max_layer: AtomicUsize::new(max_layer),
            entry_point: AtomicU128::new(entry_point.unwrap_or(ENTRY_POINT_NONE)),
            backend: IndexBackend::InMemory,
            config,
            total_nodes: AtomicU64::new(node_count),
            rng: parking_lot::Mutex::new(rand::rngs::StdRng::seed_from_u64(42)),
            ivf_index: arc_swap::ArcSwap::from_pointee(ivf_snapshot),
            ivf_rebuild_lock: parking_lot::Mutex::new(()),
            scann_index: arc_swap::ArcSwap::from_pointee(ScannSnapshot::empty()),
            scann_rebuild_lock: parking_lot::Mutex::new(()),
            // FIND-494: restored dimension — parsed from the nodes when any
            // node carries a vector (also heals pre-FIND-494 v8 images
            // without the field at load time, no sweep needed); the
            // persisted trailing field only when no node carries a vector;
            // 0 for an empty index (derived lazily / adoptable, FIND-411).
            vector_dim: AtomicUsize::new(restored_dim),
            crypto: Default::default(),
            auto_tune_state: crate::index::auto_tune::AutoTune::new_instance(),
        })
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::super::test_util::single_full_node_index;
    use super::*;
    use crate::index::graph::{HnswConfig, ENTRY_POINT_NONE};
    use crate::index::IndexBackend;
    use crate::node::{DistanceMetric, FilterBitset, VectorRepresentations};
    use portable_atomic::AtomicU128;
    use std::sync::atomic::{AtomicU64, AtomicUsize};
    #[test]
    fn roundtrip_empty_index() {
        let index = CPIndex::new();
        let bytes = index.serialize_to_bytes();
        assert!(bytes.len() >= 16, "header present");
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        assert_eq!(deser.nodes.len(), 0);
        assert_eq!(deser.config.m, index.config.m);
        assert_eq!(deser.config.distance_metric, index.config.distance_metric);
        assert_eq!(
            deser.max_layer.load(std::sync::atomic::Ordering::Relaxed),
            0
        );
    }

    #[test]
    fn roundtrip_single_full_node() {
        let index = single_full_node_index();
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        assert_eq!(deser.nodes.len(), 2);
        let node = deser.nodes.get(&42).unwrap();
        assert_eq!(node.id, 42);
        match &node.vec_data {
            VectorRepresentations::Full(v) => assert_eq!(v.as_slice(), &[0.1, 0.2, 0.3, 0.4]),
            _ => panic!("expected Full"),
        }
        let neighbors42 = deser.neighbor_index.get_neighbors(42, 0).unwrap();
        assert_eq!(neighbors42.as_slice(), &[99u128]);
    }

    #[test]
    fn roundtrip_binary_vector() {
        let nodes = dashmap::DashMap::new();
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        nodes.insert(
            1u128,
            HnswNode {
                id: 1,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::Binary(vec![0xDEADBEEFCAFEu64].into_boxed_slice()),
                storage_offset: 0,
                inv_cached_norm: 0.0,
                norm_sq: 0.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(1, 1);
        neighbor_index.set_neighbors(1, 0, smallvec::smallvec![]);
        let index = CPIndex {
            nodes,
            neighbor_index,
            max_layer: AtomicUsize::new(0),
            entry_point: AtomicU128::new(ENTRY_POINT_NONE),
            backend: IndexBackend::InMemory,
            config: HnswConfig::default(),
            total_nodes: AtomicU64::new(1),
            rng: parking_lot::Mutex::new(rand::rngs::StdRng::seed_from_u64(42)),
            ivf_index: arc_swap::ArcSwap::from_pointee(IvfSnapshot::empty()),
            ivf_rebuild_lock: parking_lot::Mutex::new(()),
            scann_index: arc_swap::ArcSwap::from_pointee(ScannSnapshot::empty()),
            scann_rebuild_lock: parking_lot::Mutex::new(()),
            vector_dim: AtomicUsize::new(0),
            crypto: Default::default(),
            auto_tune_state: crate::index::auto_tune::AutoTune::new_instance(),
        };
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        let node = deser.nodes.get(&1).unwrap();
        match &node.vec_data {
            VectorRepresentations::Binary(b) => assert_eq!(b.as_ref(), &[0xDEADBEEFCAFEu64]),
            _ => panic!("expected Binary"),
        }
    }

    #[test]
    fn roundtrip_turbo_vector() {
        let nodes = dashmap::DashMap::new();
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        nodes.insert(
            1u128,
            HnswNode {
                id: 1,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::Turbo(vec![0xAB, 0xCD].into_boxed_slice()),
                storage_offset: 0,
                inv_cached_norm: 0.0,
                norm_sq: 0.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(1, 1);
        neighbor_index.set_neighbors(1, 0, smallvec::smallvec![]);
        let index = CPIndex {
            nodes,
            neighbor_index,
            max_layer: AtomicUsize::new(0),
            entry_point: AtomicU128::new(ENTRY_POINT_NONE),
            backend: IndexBackend::InMemory,
            config: HnswConfig::default(),
            total_nodes: AtomicU64::new(1),
            rng: parking_lot::Mutex::new(rand::rngs::StdRng::seed_from_u64(42)),
            ivf_index: arc_swap::ArcSwap::from_pointee(IvfSnapshot::empty()),
            ivf_rebuild_lock: parking_lot::Mutex::new(()),
            scann_index: arc_swap::ArcSwap::from_pointee(ScannSnapshot::empty()),
            scann_rebuild_lock: parking_lot::Mutex::new(()),
            vector_dim: AtomicUsize::new(0),
            crypto: Default::default(),
            auto_tune_state: crate::index::auto_tune::AutoTune::new_instance(),
        };
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        let node = deser.nodes.get(&1).unwrap();
        match &node.vec_data {
            VectorRepresentations::Turbo(t) => assert_eq!(t.as_ref(), &[0xAB, 0xCD]),
            _ => panic!("expected Turbo"),
        }
    }

    #[test]
    fn roundtrip_sq8_vector() {
        let nodes = dashmap::DashMap::new();
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        nodes.insert(
            1u128,
            HnswNode {
                id: 1,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::SQ8(
                    vec![10i8, -20, 30, -40].into_boxed_slice(),
                    2.5,
                ),
                storage_offset: 0,
                inv_cached_norm: 0.0,
                norm_sq: 0.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(1, 1);
        neighbor_index.set_neighbors(1, 0, smallvec::smallvec![]);
        let index = CPIndex {
            nodes,
            neighbor_index,
            max_layer: AtomicUsize::new(0),
            entry_point: AtomicU128::new(ENTRY_POINT_NONE),
            backend: IndexBackend::InMemory,
            config: HnswConfig::default(),
            total_nodes: AtomicU64::new(1),
            rng: parking_lot::Mutex::new(rand::rngs::StdRng::seed_from_u64(42)),
            ivf_index: arc_swap::ArcSwap::from_pointee(IvfSnapshot::empty()),
            ivf_rebuild_lock: parking_lot::Mutex::new(()),
            scann_index: arc_swap::ArcSwap::from_pointee(ScannSnapshot::empty()),
            scann_rebuild_lock: parking_lot::Mutex::new(()),
            vector_dim: AtomicUsize::new(0),
            crypto: Default::default(),
            auto_tune_state: crate::index::auto_tune::AutoTune::new_instance(),
        };
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        let node = deser.nodes.get(&1).unwrap();
        match &node.vec_data {
            VectorRepresentations::SQ8(d, scale) => {
                assert_eq!(d.as_ref(), &[10i8, -20, 30, -40]);
                assert!((scale - 2.5).abs() < f32::EPSILON);
            }
            _ => panic!("expected SQ8"),
        }
    }

    #[test]
    fn roundtrip_none_vector() {
        let nodes = dashmap::DashMap::new();
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        nodes.insert(
            1u128,
            HnswNode {
                id: 1,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::None,
                storage_offset: 0,
                inv_cached_norm: 0.0,
                norm_sq: 0.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(1, 1);
        neighbor_index.set_neighbors(1, 0, smallvec::smallvec![]);
        let index = CPIndex {
            nodes,
            neighbor_index,
            max_layer: AtomicUsize::new(0),
            entry_point: AtomicU128::new(ENTRY_POINT_NONE),
            backend: IndexBackend::InMemory,
            config: HnswConfig::default(),
            total_nodes: AtomicU64::new(1),
            rng: parking_lot::Mutex::new(rand::rngs::StdRng::seed_from_u64(42)),
            ivf_index: arc_swap::ArcSwap::from_pointee(IvfSnapshot::empty()),
            ivf_rebuild_lock: parking_lot::Mutex::new(()),
            scann_index: arc_swap::ArcSwap::from_pointee(ScannSnapshot::empty()),
            scann_rebuild_lock: parking_lot::Mutex::new(()),
            vector_dim: AtomicUsize::new(0),
            crypto: Default::default(),
            auto_tune_state: crate::index::auto_tune::AutoTune::new_instance(),
        };
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        let node = deser.nodes.get(&1).unwrap();
        assert!(node.vec_data.is_none());
    }

    #[test]
    fn roundtrip_multiple_nodes_with_neighbors() {
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        let mut index = CPIndex::new();
        // Manually add 3 small fully-connected nodes
        let ids = [10u128, 20, 30];
        for &id in &ids {
            index.nodes.insert(
                id,
                HnswNode {
                    id,
                    bitset: FilterBitset::all_set(),
                    vec_data: VectorRepresentations::Full(vec![id as f32 / 100.0; 4]),
                    storage_offset: id as u64,
                    inv_cached_norm: 1.0,
                    norm_sq: 0.5,
                    flags: 0,
                    neighbor_lists: Vec::new(),
                },
            );
            neighbor_index.allocate(id, 1);
            neighbor_index.set_neighbors(
                id,
                0,
                smallvec::smallvec![
                    ids[(ids.iter().position(|x| *x == id).unwrap() + 1) % 3],
                    ids[(ids.iter().position(|x| *x == id).unwrap() + 2) % 3],
                ],
            );
        }
        index.neighbor_index = neighbor_index;
        index.max_layer = AtomicUsize::new(0);
        index.entry_point = AtomicU128::new(10);
        index.total_nodes = AtomicU64::new(3);
        index.config.ef_search = 200;

        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        assert_eq!(deser.nodes.len(), 3);
        assert_eq!(deser.config.ef_search, 200);

        for &id in &ids {
            let node = deser.nodes.get(&id).unwrap();
            assert_eq!(node.storage_offset, id as u64);
            let neighbors = deser.neighbor_index.get_neighbors(id, 0).unwrap();
            assert_eq!(neighbors.len(), 2);
        }
    }

    #[test]
    fn roundtrip_with_bitset_filter() {
        let mut bs = FilterBitset::new();
        bs.set_bit(0);
        bs.set_bit(2);
        bs.set_bit(127);
        let nodes = dashmap::DashMap::new();
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        nodes.insert(
            1u128,
            HnswNode {
                id: 1,
                bitset: bs.clone(),
                vec_data: VectorRepresentations::Full(vec![1.0; 8]),
                storage_offset: 100,
                inv_cached_norm: 1.0,
                norm_sq: 1.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(1, 1);
        neighbor_index.set_neighbors(1, 0, smallvec::smallvec![]);
        let index = CPIndex {
            nodes,
            neighbor_index,
            max_layer: AtomicUsize::new(0),
            entry_point: AtomicU128::new(ENTRY_POINT_NONE),
            backend: IndexBackend::InMemory,
            config: HnswConfig::default(),
            total_nodes: AtomicU64::new(1),
            rng: parking_lot::Mutex::new(rand::rngs::StdRng::seed_from_u64(42)),
            ivf_index: arc_swap::ArcSwap::from_pointee(IvfSnapshot::empty()),
            ivf_rebuild_lock: parking_lot::Mutex::new(()),
            scann_index: arc_swap::ArcSwap::from_pointee(ScannSnapshot::empty()),
            scann_rebuild_lock: parking_lot::Mutex::new(()),
            vector_dim: AtomicUsize::new(0),
            crypto: Default::default(),
            auto_tune_state: crate::index::auto_tune::AutoTune::new_instance(),
        };
        let data = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&data, true).unwrap();
        let node = deser.nodes.get(&1).unwrap();
        assert!(node.bitset.has_bit(0));
        assert!(!node.bitset.has_bit(1));
        assert!(node.bitset.has_bit(2));
        assert!(node.bitset.has_bit(127));
    }

    // ── FIND-494: persisted vector dimension ──

    fn dimensioned_index(dim: usize) -> CPIndex {
        let index = CPIndex::new();
        let vec = vec![0.5f32; dim];
        index
            .add(
                1,
                FilterBitset::new(),
                VectorRepresentations::Full(vec.clone()),
                0,
            )
            .unwrap();
        index
            .add(2, FilterBitset::new(), VectorRepresentations::Full(vec), 0)
            .unwrap();
        index
    }

    #[test]
    fn vector_dimension_persisted_roundtrip_without_sweep() {
        let index = dimensioned_index(4);
        assert_eq!(
            index.vector_dim.load(std::sync::atomic::Ordering::Relaxed),
            4,
            "add() must establish the cached dimension"
        );
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        // Asserted BEFORE any vector_dimension() call: restoration must not
        // need the O(N) sweep — the atomic itself carries the persisted dim.
        assert_eq!(
            deser.vector_dim.load(std::sync::atomic::Ordering::Relaxed),
            4,
            "persisted dimension must be restored into the atomic on reopen"
        );
        assert_eq!(deser.vector_dimension(), Some(4));
    }

    #[test]
    fn vector_dimension_legacy_payload_without_field_still_derives() {
        // Simulate a v8 image written before FIND-494: same bytes minus the
        // trailing persisted-dimension field.
        let index = dimensioned_index(4);
        let bytes = index.serialize_to_bytes();
        let legacy = &bytes[..bytes.len() - 8];
        let deser = CPIndex::deserialize_from_bytes(legacy, true).unwrap();
        assert_eq!(
            deser.vector_dim.load(std::sync::atomic::Ordering::Relaxed),
            4,
            "no persisted field: dimension captured while parsing the nodes (healed at load, no sweep)"
        );
        assert_eq!(deser.vector_dimension(), Some(4));
    }

    #[test]
    fn vector_dimension_corrupt_persisted_field_falls_back_to_parsed() {
        // The VNDX header has no checksum: torn trailing bytes must not
        // brick an intact index. A persisted value disagreeing with the
        // parsed nodes is discarded in favour of the parsed dimension.
        let index = dimensioned_index(4);
        let mut bytes = index.serialize_to_bytes();
        let sz = bytes.len();
        bytes[sz - 8..].copy_from_slice(&999u64.to_le_bytes());
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        assert_eq!(
            deser.vector_dim.load(std::sync::atomic::Ordering::Relaxed),
            4,
            "corrupt persisted dimension must not poison the restored index"
        );
        assert_eq!(deser.vector_dimension(), Some(4));
    }

    #[test]
    fn vector_dimension_roundtrip_with_ivf_snapshot_present() {
        // The persisted field sits AFTER the IVF block: exercise the seam
        // with ivf_present == 1 so an off-by-one there cannot slip through.
        use crate::index::ivf::{IvfConfig, IvfIndex};
        let index = dimensioned_index(2);
        let ivf = IvfIndex::build_with_dimension(&index.nodes, &IvfConfig::default(), Some(2));
        index.ivf_index.store(std::sync::Arc::new(IvfSnapshot {
            index: Some(ivf),
            built_at_node_count: index.nodes.len(),
        }));
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        assert_eq!(
            deser.vector_dim.load(std::sync::atomic::Ordering::Relaxed),
            2,
            "dimension must survive a roundtrip with an IVF snapshot present"
        );
        assert!(
            deser.ivf_index.load_full().index.is_some(),
            "the IVF snapshot itself must also survive the roundtrip"
        );
    }

    #[test]
    fn vector_dimension_emptied_index_adopts_new_dimension_after_reopen() {
        // FIND-411 end-to-end: fill (dim 4) → empty via remove_node →
        // persist → reopen → a dim-3 vector must be adoptable.
        let index = dimensioned_index(4);
        index.remove_node(1);
        index.remove_node(2);
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        assert_eq!(deser.vector_dimension(), None);
        deser
            .add(
                7,
                FilterBitset::new(),
                VectorRepresentations::Full(vec![0.5; 3]),
                0,
            )
            .unwrap();
        assert_eq!(deser.vector_dimension(), Some(3));
    }

    #[test]
    fn vector_dimension_persisted_is_only_source_when_nodes_carry_no_vector() {
        // The one case where the persisted field is load-bearing: every
        // node's vector was later updated to `None` (validate_node keeps
        // the established atomic), so the parse finds no ground truth and
        // only the trailing field remembers the dimension. Deleting the
        // field read must turn this red (restored would be 0).
        let index = dimensioned_index(4);
        for id in [1u128, 2] {
            index
                .add(id, FilterBitset::new(), VectorRepresentations::None, 0)
                .unwrap();
        }
        assert_eq!(
            index.vector_dim.load(std::sync::atomic::Ordering::Relaxed),
            4,
            "updating vectors to None must not clear the established dimension"
        );
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        assert_eq!(
            deser.vector_dim.load(std::sync::atomic::Ordering::Relaxed),
            4,
            "persisted dimension must be the only source when no node carries a vector"
        );
        assert_eq!(deser.vector_dimension(), Some(4));
    }

    #[test]
    fn vector_dimension_empty_index_ignores_persisted_field() {
        // FIND-411: an emptied base must adopt a new dimension — a stale
        // persisted value on an empty index must not pin it.
        let index = CPIndex::new();
        index
            .vector_dim
            .store(7, std::sync::atomic::Ordering::Relaxed);
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        assert_eq!(
            deser.vector_dim.load(std::sync::atomic::Ordering::Relaxed),
            0,
            "empty index must ignore the persisted dimension"
        );
        assert_eq!(deser.vector_dimension(), None);
    }

    // ── Error handling ──

    fn unwrap_io_err<T>(result: std::io::Result<T>) -> std::io::Error {
        match result {
            Err(e) => e,
            Ok(_) => panic!("expected Err"),
        }
    }

    #[test]
    fn deserialize_truncated_header() {
        let err = unwrap_io_err(CPIndex::deserialize_from_bytes(&[0u8; 10], true));
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn deserialize_wrong_magic() {
        let index = CPIndex::new();
        let mut bytes = index.serialize_to_bytes();
        bytes[0..4].copy_from_slice(b"BAD!");
        let err = unwrap_io_err(CPIndex::deserialize_from_bytes(&bytes, true));
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        let msg = err.to_string();
        assert!(
            msg.contains("Index format") || msg.contains("magic"),
            "wrong magic: {msg}"
        );
    }

    #[test]
    fn deserialize_wrong_version() {
        let index = CPIndex::new();
        let mut bytes = index.serialize_to_bytes();
        bytes[4] = 0xFF;
        bytes[5] = 0xFF;
        let err = unwrap_io_err(CPIndex::deserialize_from_bytes(&bytes, true));
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn deserialize_node_count_exceeds_remaining() {
        let index = CPIndex::new();
        let mut bytes = index.serialize_to_bytes();
        // Patch node_count to an absurdly high value. Offset from the end:
        // node_count (8) + ivf_present (1) + persisted vector_dim (8,
        // FIND-494) — it is no longer the last field of the payload.
        let sz = bytes.len();
        let nc_offset = sz - 17;
        bytes[nc_offset..nc_offset + 8].copy_from_slice(&u64::MAX.to_le_bytes());
        let err = unwrap_io_err(CPIndex::deserialize_from_bytes(&bytes, true));
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn deserialize_truncated_in_middle() {
        let index = single_full_node_index();
        let bytes = index.serialize_to_bytes();
        // Truncate past the "too small" guard (header + max_layer = 24) but before
        // the node data — triggers UnexpectedEof from take_bytes.
        let truncated = &bytes[..bytes.len() - 10];
        let err = unwrap_io_err(CPIndex::deserialize_from_bytes(truncated, true));
        assert_eq!(err.kind(), std::io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn compact_csr_schema_v1_roundtrip_and_smaller_than_legacy_v0() {
        let index = CPIndex::new_with_config(HnswConfig {
            m: 8,
            m_max0: 16,
            ef_construction: 32,
            ef_search: 32,
            ml: 1.0 / (8_f64).ln(),
            distance_metric: DistanceMetric::Cosine,
            flat_threshold: None,
            ..HnswConfig::default()
        });
        for i in 0..64u128 {
            let v: Vec<f32> = (0..8)
                .map(|d| ((i as usize * 7 + d) as f32).sin() + 0.1)
                .collect();
            index
                .add(
                    i + 1,
                    FilterBitset::all_set(),
                    VectorRepresentations::Full(v),
                    0,
                )
                .expect("insert");
        }

        // Legacy schema_version = 0 image (16B per neighbor ID).
        let v0_header = crate::binary_header::Header::new(*b"VNDX", VECTOR_INDEX_VERSION, 0);
        let mut v0_bytes = v0_header.serialize().to_vec();
        index
            .serialize_payload_with_schema(&mut v0_bytes, crate::binary_header::Header::SIZE, 0)
            .expect("serialize v0");

        // New compact CSR schema_version = 1 image (4B u32 slots per neighbor).
        let v1_bytes = index.serialize_to_bytes();
        let v1_header = crate::binary_header::Header::deserialize(&v1_bytes[..16]).unwrap();
        assert_eq!(v1_header.format_version, VECTOR_INDEX_VERSION);
        assert_eq!(v1_header.schema_version, VECTOR_INDEX_COMPACT_SCHEMA);
        assert!(
            v1_bytes.len() < v0_bytes.len(),
            "compact CSR schema v1 ({}B) must be smaller than legacy v0 ({}B)",
            v1_bytes.len(),
            v0_bytes.len()
        );

        // Both decode identically and v0 re-saves cleanly as v1.
        let from_v0 = CPIndex::deserialize_from_bytes(&v0_bytes, false).expect("decode v0");
        let from_v1 = CPIndex::deserialize_from_bytes(&v1_bytes, false).expect("decode v1");
        assert_eq!(from_v0.nodes.len(), from_v1.nodes.len());
        assert_eq!(from_v0.get_entry_point(), from_v1.get_entry_point());
        for id in 1..=64u128 {
            assert_eq!(
                from_v0.neighbor_index.get_neighbors(id, 0),
                from_v1.neighbor_index.get_neighbors(id, 0),
                "layer-0 neighbors mismatch for node {id}"
            );
        }

        let upgraded = from_v0.serialize_to_bytes();
        let up_hdr = crate::binary_header::Header::deserialize(&upgraded[..16]).unwrap();
        assert_eq!(up_hdr.schema_version, VECTOR_INDEX_COMPACT_SCHEMA);
    }

    #[test]
    fn compact_csr_schema_v1_preserves_dangling_orphan_via_overflow() {
        let index = single_full_node_index();
        let mut neighbors = index.neighbor_index.get_neighbors(42, 0).unwrap();
        neighbors.push(999_999u128);
        index.neighbor_index.set_neighbors(42, 0, neighbors);

        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, false).expect("decode with overflow");
        let got = deser.neighbor_index.get_neighbors(42, 0).unwrap();
        assert!(
            got.contains(&999_999u128),
            "dangling orphan ID must be preserved via CSR overflow table: {got:?}"
        );
        assert!(got.contains(&99u128));
    }

    #[test]
    fn deserialize_rejects_future_schema_version() {
        let index = single_full_node_index();
        let mut bytes = index.serialize_to_bytes();
        bytes[6..8].copy_from_slice(&99u16.to_le_bytes());
        let err = unwrap_io_err(CPIndex::deserialize_from_bytes(&bytes, false));
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        assert!(err.to_string().contains("schema_version"));
    }

    #[test]
    fn deserialize_rejects_absurd_csr_overflow_count_without_oom() {
        // Layout before trailing ivf_present (1B) + vector_dim (8B):
        // overflow_count (u32, 4B) at len - 13..len - 9 when overflow is empty.
        let index = single_full_node_index();
        let mut bytes = index.serialize_to_bytes();
        let ov_offset = bytes.len() - 13;
        bytes[ov_offset..ov_offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        let err = unwrap_io_err(CPIndex::deserialize_from_bytes(&bytes, false));
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        assert!(err.to_string().contains("csr_overflow_count"));
    }

    #[test]
    fn deserialize_rejects_duplicate_and_oob_csr_overflow_idx() {
        let index = single_full_node_index();
        let mut neighbors = index.neighbor_index.get_neighbors(42, 0).unwrap();
        neighbors.push(999_999u128);
        index.neighbor_index.set_neighbors(42, 0, neighbors);
        let base = index.serialize_to_bytes();
        // Trailing layout with 1 overflow entry:
        // [overflow_idx: u64 (8B)][raw_id: u128 (16B)][ivf_present: 1B][vector_dim: 8B]
        let idx_offset = base.len() - (8 + 16 + 1 + 8);

        let mut oob = base.clone();
        oob[idx_offset..idx_offset + 8].copy_from_slice(&9999u64.to_le_bytes());
        let err = unwrap_io_err(CPIndex::deserialize_from_bytes(&oob, false));
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        assert!(err.to_string().contains("out of bounds"));

        // Inject a second identical overflow entry (idx = 1, same as existing).
        let mut dup = Vec::with_capacity(base.len() + 24);
        let ov_count_offset = idx_offset - 4;
        dup.extend_from_slice(&base[..ov_count_offset]);
        dup.extend_from_slice(&2u32.to_le_bytes());
        dup.extend_from_slice(&base[idx_offset..idx_offset + 24]);
        dup.extend_from_slice(&base[idx_offset..idx_offset + 24]);
        dup.extend_from_slice(&base[idx_offset + 24..]);
        let err = unwrap_io_err(CPIndex::deserialize_from_bytes(&dup, false));
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        assert!(err.to_string().contains("duplicate"));
    }

    #[test]
    fn compact_csr_schema_v1_roundtrips_vectorless_nodes() {
        let index = CPIndex::new();
        for id in [1u128, 2, 3] {
            index
                .add(id, FilterBitset::new(), VectorRepresentations::None, 0)
                .expect("vectorless insert");
        }
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, false).expect("decode vectorless v1");
        assert_eq!(deser.nodes.len(), 3);
    }

    #[test]
    fn serialize_mmapfull_none_fails() {
        let nodes = dashmap::DashMap::new();
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        nodes.insert(
            1u128,
            HnswNode {
                id: 1,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::MmapFull(None),
                storage_offset: 0,
                inv_cached_norm: 0.0,
                norm_sq: 0.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(1, 1);
        neighbor_index.set_neighbors(1, 0, smallvec::smallvec![]);
        let index = CPIndex {
            nodes,
            neighbor_index,
            max_layer: AtomicUsize::new(0),
            entry_point: AtomicU128::new(ENTRY_POINT_NONE),
            backend: IndexBackend::InMemory,
            config: HnswConfig::default(),
            total_nodes: AtomicU64::new(1),
            rng: parking_lot::Mutex::new(rand::rngs::StdRng::seed_from_u64(42)),
            ivf_index: arc_swap::ArcSwap::from_pointee(IvfSnapshot::empty()),
            ivf_rebuild_lock: parking_lot::Mutex::new(()),
            scann_index: arc_swap::ArcSwap::from_pointee(ScannSnapshot::empty()),
            scann_rebuild_lock: parking_lot::Mutex::new(()),
            vector_dim: AtomicUsize::new(0),
            crypto: Default::default(),
            auto_tune_state: crate::index::auto_tune::AutoTune::new_instance(),
        };
        let err = index
            .serialize_to_writer(&mut std::io::Cursor::new(Vec::new()))
            .unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn euclidean_metric_roundtrip() {
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        let mut index = CPIndex::new_with_config(HnswConfig {
            distance_metric: DistanceMetric::Euclidean,
            ..Default::default()
        });
        index.nodes.insert(
            1u128,
            HnswNode {
                id: 1,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::Full(vec![0.5; 4]),
                storage_offset: 0,
                inv_cached_norm: 1.0,
                norm_sq: 0.25,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(1, 1);
        neighbor_index.set_neighbors(1, 0, smallvec::smallvec![]);
        index.neighbor_index = neighbor_index;
        index.entry_point = AtomicU128::new(ENTRY_POINT_NONE);
        index.total_nodes = AtomicU64::new(1);

        let data = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&data, true).unwrap();
        assert_eq!(deser.config.distance_metric, DistanceMetric::Euclidean);
    }

    #[test]
    fn flat_threshold_roundtrip() {
        let config = HnswConfig {
            flat_threshold: Some(5000),
            ..Default::default()
        };
        let index = CPIndex::new_with_config(config);
        let data = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&data, true).unwrap();
        assert_eq!(deser.config.flat_threshold, Some(5000));

        // None roundtrip
        let config2 = HnswConfig {
            flat_threshold: None,
            ..Default::default()
        };
        let index2 = CPIndex::new_with_config(config2);
        let data2 = index2.serialize_to_bytes();
        let deser2 = CPIndex::deserialize_from_bytes(&data2, true).unwrap();
        assert_eq!(deser2.config.flat_threshold, None);
    }

    #[test]
    #[ignore = "timestamps differ between serialize_to_bytes (calls writer internally) and direct serialize_to_writer call -- Header::new() uses SystemTime::now()"]
    fn to_bytes_matches_writer() {
        let index = single_full_node_index();
        let bytes = index.serialize_to_bytes();
        let mut buf = Vec::new();
        index.serialize_to_writer(&mut buf).unwrap();
        assert_eq!(bytes, buf);
    }

    #[test]
    fn config_preserved_after_roundtrip() {
        let config = HnswConfig {
            m: 16,
            m_max0: 32,
            ef_construction: 200,
            ef_search: 50,
            ml: 0.5,
            ..Default::default()
        };
        let index = CPIndex::new_with_config(config.clone());
        let data = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&data, true).unwrap();
        assert_eq!(deser.config.m, config.m);
        assert_eq!(deser.config.m_max0, config.m_max0);
        assert_eq!(deser.config.ef_construction, config.ef_construction);
        assert_eq!(deser.config.ef_search, config.ef_search);
        assert!((deser.config.ml - config.ml).abs() < f64::EPSILON);
    }

    #[cfg(miri)]
    #[test]
    #[ignore] // croaring (C FFI) can't run under Miri
    fn miri_serialize_roundtrip_empty() {
        let index = CPIndex::new();
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        assert_eq!(deser.nodes.len(), 0);
    }

    #[cfg(miri)]
    #[test]
    #[ignore] // croaring (C FFI) can't run under Miri
    fn miri_serialize_roundtrip_full_vector() {
        let index = single_full_node_index();
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        assert_eq!(deser.nodes.len(), 2);
        let node = deser.nodes.get(&42).unwrap();
        match &node.vec_data {
            VectorRepresentations::Full(v) => assert_eq!(v.as_slice(), &[0.1, 0.2, 0.3, 0.4]),
            _ => panic!("expected Full"),
        }
    }

    #[cfg(miri)]
    #[test]
    #[ignore] // croaring (C FFI) can't run under Miri
    fn miri_serialize_roundtrip_binary() {
        let nodes = dashmap::DashMap::new();
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        nodes.insert(
            1u128,
            HnswNode {
                id: 1,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::Binary(vec![0xDEADBEEFCAFEu64].into_boxed_slice()),
                storage_offset: 0,
                inv_cached_norm: 0.0,
                norm_sq: 0.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(1, 1);
        neighbor_index.set_neighbors(1, 0, smallvec::smallvec![]);
        let index = CPIndex {
            nodes,
            neighbor_index,
            max_layer: AtomicUsize::new(0),
            entry_point: AtomicU128::new(ENTRY_POINT_NONE),
            backend: IndexBackend::InMemory,
            config: HnswConfig::default(),
            total_nodes: AtomicU64::new(1),
            rng: parking_lot::Mutex::new(rand::rngs::StdRng::seed_from_u64(42)),
            ivf_index: arc_swap::ArcSwap::from_pointee(IvfSnapshot::empty()),
            ivf_rebuild_lock: parking_lot::Mutex::new(()),
            scann_index: arc_swap::ArcSwap::from_pointee(ScannSnapshot::empty()),
            scann_rebuild_lock: parking_lot::Mutex::new(()),
            vector_dim: AtomicUsize::new(0),
            crypto: Default::default(),
            auto_tune_state: crate::index::auto_tune::AutoTune::new_instance(),
        };
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        let node = deser.nodes.get(&1).unwrap();
        match &node.vec_data {
            VectorRepresentations::Binary(b) => assert_eq!(b.as_ref(), &[0xDEADBEEFCAFEu64]),
            _ => panic!("expected Binary"),
        }
    }

    #[cfg(miri)]
    #[test]
    #[ignore] // croaring (C FFI) can't run under Miri
    fn miri_serialize_roundtrip_turbo() {
        let nodes = dashmap::DashMap::new();
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        nodes.insert(
            1u128,
            HnswNode {
                id: 1,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::Turbo(vec![0xAB, 0xCD].into_boxed_slice()),
                storage_offset: 0,
                inv_cached_norm: 0.0,
                norm_sq: 0.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(1, 1);
        neighbor_index.set_neighbors(1, 0, smallvec::smallvec![]);
        let index = CPIndex {
            nodes,
            neighbor_index,
            max_layer: AtomicUsize::new(0),
            entry_point: AtomicU128::new(ENTRY_POINT_NONE),
            backend: IndexBackend::InMemory,
            config: HnswConfig::default(),
            total_nodes: AtomicU64::new(1),
            rng: parking_lot::Mutex::new(rand::rngs::StdRng::seed_from_u64(42)),
            ivf_index: arc_swap::ArcSwap::from_pointee(IvfSnapshot::empty()),
            ivf_rebuild_lock: parking_lot::Mutex::new(()),
            scann_index: arc_swap::ArcSwap::from_pointee(ScannSnapshot::empty()),
            scann_rebuild_lock: parking_lot::Mutex::new(()),
            vector_dim: AtomicUsize::new(0),
            crypto: Default::default(),
            auto_tune_state: crate::index::auto_tune::AutoTune::new_instance(),
        };
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        let node = deser.nodes.get(&1).unwrap();
        match &node.vec_data {
            VectorRepresentations::Turbo(t) => assert_eq!(t.as_ref(), &[0xAB, 0xCD]),
            _ => panic!("expected Turbo"),
        }
    }

    #[cfg(miri)]
    #[test]
    #[ignore] // croaring (C FFI) can't run under Miri
    fn miri_serialize_roundtrip_sq8() {
        let nodes = dashmap::DashMap::new();
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        nodes.insert(
            1u128,
            HnswNode {
                id: 1,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::SQ8(
                    vec![10i8, -20, 30, -40].into_boxed_slice(),
                    2.5,
                ),
                storage_offset: 0,
                inv_cached_norm: 0.0,
                norm_sq: 0.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(1, 1);
        neighbor_index.set_neighbors(1, 0, smallvec::smallvec![]);
        let index = CPIndex {
            nodes,
            neighbor_index,
            max_layer: AtomicUsize::new(0),
            entry_point: AtomicU128::new(ENTRY_POINT_NONE),
            backend: IndexBackend::InMemory,
            config: HnswConfig::default(),
            total_nodes: AtomicU64::new(1),
            rng: parking_lot::Mutex::new(rand::rngs::StdRng::seed_from_u64(42)),
            ivf_index: arc_swap::ArcSwap::from_pointee(IvfSnapshot::empty()),
            ivf_rebuild_lock: parking_lot::Mutex::new(()),
            scann_index: arc_swap::ArcSwap::from_pointee(ScannSnapshot::empty()),
            scann_rebuild_lock: parking_lot::Mutex::new(()),
            vector_dim: AtomicUsize::new(0),
            crypto: Default::default(),
            auto_tune_state: crate::index::auto_tune::AutoTune::new_instance(),
        };
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        let node = deser.nodes.get(&1).unwrap();
        match &node.vec_data {
            VectorRepresentations::SQ8(d, scale) => {
                assert_eq!(d.as_ref(), &[10i8, -20, 30, -40]);
                assert!((scale - 2.5).abs() < f32::EPSILON);
            }
            _ => panic!("expected SQ8"),
        }
    }

    #[cfg(miri)]
    #[test]
    #[ignore] // croaring (C FFI) can't run under Miri
    fn miri_serialize_roundtrip_none() {
        let nodes = dashmap::DashMap::new();
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        nodes.insert(
            1u128,
            HnswNode {
                id: 1,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::None,
                storage_offset: 0,
                inv_cached_norm: 0.0,
                norm_sq: 0.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(1, 1);
        neighbor_index.set_neighbors(1, 0, smallvec::smallvec![]);
        let index = CPIndex {
            nodes,
            neighbor_index,
            max_layer: AtomicUsize::new(0),
            entry_point: AtomicU128::new(ENTRY_POINT_NONE),
            backend: IndexBackend::InMemory,
            config: HnswConfig::default(),
            total_nodes: AtomicU64::new(1),
            rng: parking_lot::Mutex::new(rand::rngs::StdRng::seed_from_u64(42)),
            ivf_index: arc_swap::ArcSwap::from_pointee(IvfSnapshot::empty()),
            ivf_rebuild_lock: parking_lot::Mutex::new(()),
            scann_index: arc_swap::ArcSwap::from_pointee(ScannSnapshot::empty()),
            scann_rebuild_lock: parking_lot::Mutex::new(()),
            vector_dim: AtomicUsize::new(0),
            crypto: Default::default(),
            auto_tune_state: crate::index::auto_tune::AutoTune::new_instance(),
        };
        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        let node = deser.nodes.get(&1).unwrap();
        assert!(node.vec_data.is_none());
    }

    #[cfg(miri)]
    #[test]
    #[ignore] // croaring (C FFI) can't run under Miri
    fn miri_serialize_roundtrip_all_variants_together() {
        // Build an index with all vector variants to test mixed serialization.
        let neighbor_index = crate::index::neighbor_index::HnswNeighborIndex::new();
        let mut index = CPIndex::new();
        // Clear default empty state
        index.nodes.clear();

        // Full
        index.nodes.insert(
            1,
            HnswNode {
                id: 1,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::Full(vec![0.1, 0.2, 0.3, 0.4]),
                storage_offset: 0,
                inv_cached_norm: 1.0,
                norm_sq: 1.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(1, 1);
        neighbor_index.set_neighbors(1, 0, smallvec::smallvec![2, 3]);
        // Binary
        index.nodes.insert(
            2,
            HnswNode {
                id: 2,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::Binary(vec![0xAA, 0xBB].into_boxed_slice()),
                storage_offset: 0,
                inv_cached_norm: 0.0,
                norm_sq: 0.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(2, 1);
        neighbor_index.set_neighbors(2, 0, smallvec::smallvec![1, 3]);
        // Turbo
        index.nodes.insert(
            3,
            HnswNode {
                id: 3,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::Turbo(vec![0x10, 0x20].into_boxed_slice()),
                storage_offset: 0,
                inv_cached_norm: 0.0,
                norm_sq: 0.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(3, 1);
        neighbor_index.set_neighbors(3, 0, smallvec::smallvec![1, 2]);
        // None
        index.nodes.insert(
            4,
            HnswNode {
                id: 4,
                bitset: FilterBitset::new(),
                vec_data: VectorRepresentations::None,
                storage_offset: 0,
                inv_cached_norm: 0.0,
                norm_sq: 0.0,
                flags: 0,
                neighbor_lists: Vec::new(),
            },
        );
        neighbor_index.allocate(4, 1);
        neighbor_index.set_neighbors(4, 0, smallvec::smallvec![]);
        index.neighbor_index = neighbor_index;

        index.max_layer = AtomicUsize::new(0);
        index.entry_point = AtomicU128::new(1);
        index.total_nodes = AtomicU64::new(4);

        let bytes = index.serialize_to_bytes();
        let deser = CPIndex::deserialize_from_bytes(&bytes, true).unwrap();
        assert_eq!(deser.nodes.len(), 4);
    }
}
