//! Storage engine: persistent vector store, WAL, HNSW index coordination.

pub mod archive;
pub(crate) mod engine;
pub mod lock;
pub(crate) mod ops;
pub mod vfile;
pub(crate) mod vfile_crypto;
pub(crate) mod vfile_mmap;
pub(crate) mod wal;

// Re-export public types from engine
pub use engine::{
    BackendKind, BackendPartition, BatchInsertOptions, EvictionReport, FsSnapshot, IndexReader,
    IndexRebuildReport, InsertMode, LockedVectorStore, MemoryStats, MergeReport, PipelineMode,
    PipelineReport, StorageEngine, VacuumReport,
};
// FIND-1082: the trust-boundary path guard shared by the HTTP and MCP surfaces.
pub use ops::validate_index_root;
