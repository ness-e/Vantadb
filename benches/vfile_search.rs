// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! DRV-130 T3: File-backed search benchmark.
//!
//! Measures search_nearest with a populated vfile (file-backed: real I/O
//! through a tempdir file) vs in-memory search (no I/O). Includes a
//! compacted variant that rewrites the File in BFS order to test locality
//! improvement.
//!
//! Run with:
//!   RUST_LOG=debug cargo bench --bench vfile_search 2>&1 | grep PROFILE
//!
//! The debug log shows SearchProfile counters: vfile_reads, unique_pages,
//! compute_ns, candidates_seen — to quantify the I/O vs compute breakdown.

use criterion::{criterion_group, criterion_main, Criterion};
use std::hint::black_box;
use std::path::PathBuf;
use tempfile::tempdir;
use vantadb::index::VectorRepresentations;
use vantadb::index::{CPIndex, HnswConfig, IndexType};
use vantadb::node::{DiskNodeHeader, DistanceMetric, FilterBitset};
use vantadb::storage::archive::{compact_layout, reindex_nodes, traverse_graph};
use vantadb::storage::vfile::File;

mod common;

const DIMS: usize = 128;
const N_VECTORS: usize = 10_000;
const N_QUERIES: usize = 200;
const TOP_K: usize = 10;
const SEED: u64 = 42;

fn populate_vfile(vstore: &mut File, vectors: &[Vec<f32>]) {
    let hdr_size = std::mem::size_of::<DiskNodeHeader>() as u64;
    let align: u64 = 64;
    let mut offset = vstore.write_cursor;
    for (id, vec) in vectors.iter().enumerate() {
        let vec_offset = offset + hdr_size;
        let mut header = DiskNodeHeader::new(id as u128);
        header.vector_len = vec.len() as u32;
        header.vector_offset = vec_offset;
        vstore.write_header(offset, &header).unwrap();
        let bytes: Vec<u8> = vec.iter().flat_map(|v| v.to_le_bytes()).collect();
        vstore.mmap_bytes_mut().unwrap()[vec_offset as usize..][..bytes.len()]
            .copy_from_slice(&bytes);
        let node_size = hdr_size + (vec.len() as u64 * 4);
        offset = ((offset + node_size + align - 1) / align) * align;
    }
    vstore.write_cursor = offset;
}

fn build_index(vectors: &[Vec<f32>]) -> CPIndex {
    let config = HnswConfig {
        m: 32,
        m_max0: 64,
        ef_construction: 400,
        ef_search: 100,
        ml: 1.0 / (32_f64).ln(),
        distance_metric: DistanceMetric::Cosine,
        flat_threshold: None,
        index_type: IndexType::Hnsw,
        auto_tune: false,
    };
    let index = CPIndex::new_with_config(config);
    let align: u64 = 64;
    let hdr_size = std::mem::size_of::<DiskNodeHeader>() as u64;
    let mut offset = align;
    for (id, vec) in vectors.iter().enumerate() {
        let rep = VectorRepresentations::Full(vec.clone());
        let _ = index.add(id as u128, FilterBitset::all_set(), rep, offset);
        let node_size = hdr_size + (vec.len() as u64 * 4);
        offset = ((offset + node_size + align - 1) / align) * align;
    }
    index
}

fn search_in_memory(index: &CPIndex, queries: &[Vec<f32>]) {
    for q in queries {
        black_box(index.search_nearest(q, None, None, &FilterBitset::all_set(), TOP_K, None));
    }
}

fn search_with_vfile(index: &CPIndex, queries: &[Vec<f32>], vfile: &File) {
    for q in queries {
        black_box(index.search_nearest(
            q,
            None,
            None,
            &FilterBitset::all_set(),
            TOP_K,
            Some(vfile),
        ));
    }
}

fn build_compacted(vectors: &[Vec<f32>]) -> (CPIndex, File, tempfile::TempDir) {
    let dir = tempdir().expect("tempdir");
    let vfile_path: PathBuf = [dir.path().to_str().unwrap(), "vstore.vanta"]
        .iter()
        .collect();
    let index = build_index(vectors);

    let hdr_size = std::mem::size_of::<DiskNodeHeader>() as u64;
    let total_size = 64 + vectors.len() as u64 * (hdr_size + 128 * 4 + 64);
    let mut vfile = File::open(vfile_path, total_size).expect("File::open");
    populate_vfile(&mut vfile, vectors);

    let ep = index.get_entry_point().expect("entry point");
    let bfs_order = traverse_graph(&index, ep);
    let (offset_map, _new_size) =
        compact_layout(&mut vfile, &index, &bfs_order, hdr_size).expect("compact_layout");
    reindex_nodes(&index, &offset_map);

    // Return the TempDir guard: dropping it deletes the directory while the
    // mapped vfile is still open (fails on Windows, skews later iterations).
    (index, vfile, dir)
}

fn bench_vfile_search(c: &mut Criterion) {
    // Deterministic centered unit-norm vectors shared via `common::gen_unit_f32` (U-140).
    let vectors = common::gen_unit_f32(N_VECTORS, DIMS, SEED);
    let queries = common::gen_unit_f32(N_QUERIES, DIMS, SEED + 1);

    let index = build_index(&vectors);
    // File-backed (not in-memory): the with_vfile arm must do real I/O,
    // otherwise it measures the same thing as in_memory under another name.
    let vfile_dir = tempdir().expect("tempdir");
    let vfile_path: PathBuf = [vfile_dir.path().to_str().unwrap(), "vfile_bench.vanta"]
        .iter()
        .collect();
    let mut vfile = File::open(vfile_path, 64 * 1024 * 1024).expect("File::open");
    populate_vfile(&mut vfile, &vectors);

    let (compacted_index, compacted_vfile, _compacted_dir) = build_compacted(&vectors);

    let mut group = c.benchmark_group("vfile_search");
    group.throughput(criterion::Throughput::Elements(N_QUERIES as u64));
    group.sample_size(10);
    group.measurement_time(std::time::Duration::from_secs(5));
    group.warm_up_time(std::time::Duration::from_secs(2));

    group.bench_function("in_memory", |b| {
        b.iter(|| search_in_memory(&index, black_box(&queries)));
    });

    group.bench_function("with_vfile", |b| {
        b.iter(|| search_with_vfile(&index, black_box(&queries), &vfile));
    });

    group.bench_function("with_vfile_compacted", |b| {
        b.iter(|| search_with_vfile(&compacted_index, black_box(&queries), &compacted_vfile));
    });

    group.finish();
}

fn bench_setup_overhead(c: &mut Criterion) {
    let vectors = common::gen_unit_f32(N_VECTORS, DIMS, SEED);
    let index = build_index(&vectors);
    let ep = index.get_entry_point().expect("entry point");
    c.bench_function("populate_vfile", |b| {
        b.iter(|| {
            let mut vf = File::create_in_memory(16 * 1024 * 1024);
            populate_vfile(&mut vf, black_box(&vectors));
        });
    });
    c.bench_function("build_index", |b| {
        b.iter(|| black_box(build_index(black_box(&vectors))));
    });
    // U-142 micro-bench: HNSW BFS traversal used during VantaFile compaction.
    // (`GraphTraverser::{bfs_traverse, dfs_traverse}` in `src/graph.rs` are
    // tracked as a separate `benches/graph_traversal.rs` follow-up.)
    c.bench_function("traverse_graph_bfs_10k", |b| {
        b.iter(|| black_box(traverse_graph(black_box(&index), black_box(ep))));
    });
}

criterion_group!(benches, bench_vfile_search, bench_setup_overhead);
criterion_main!(benches);
