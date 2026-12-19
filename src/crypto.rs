//! AES-256-GCM primitives and envelope format for VantaDB.
//!
//! Provides [`Cipher`](crate::crypto::Cipher) for encrypt/decrypt operations and [`EncryptionStream`](crate::crypto::EncryptionStream)
//! for transparent Read/Write wrapping of storage streams.
//!
//! **Scope (2026-10-21, ADR-0057 W6):** with the `encryption` feature
//! compiled **and** a master key configured, the four independent on-disk
//! write paths of the core are encrypted at rest with per-artefact AEAD
//! envelopes: the **WAL** (format v4), the **VantaFile** segments (format
//! v3), the **HNSW index image** (format v9) and the **backend key-value
//! store** (per value) — and, by transit, the text index and the snapshots.
//!
//! What is **not** covered (the honest limits, see `SECURITY.md`): the
//! backend's **keys** stay in cleartext, the structural metadata (sizes,
//! counts, timestamps) stays in cleartext, the master key lives in the
//! process memory while the database is open, and the encryption registry
//! must never be separated from the database — losing it loses the data.
//!
//! Encryption is **opt-in twice**: the `encryption` cargo feature is not in
//! `default`, and without a master key the bytes on disk are byte-identical
//! to a build without the feature. A plaintext database is **never** migrated
//! implicitly (ADR-0057 D7); see
//! `docs/user/operations/CONFIGURATION.md` (`encryption_key`) and the runbook
//! `docs/user/operations/security/KEY_RUNBOOK.md`.
//!
//! # At-rest primitives (ADR-0057, wave W1)
//!
//! This module also carries the **shared infrastructure** the at-rest wiring
//! needs:
//!
//! * [`registry`](crate::crypto::registry) — the per-artefact DEK registry (master → KEK → DEK), the
//!   `epoch ‖ counter` nonce allocator and the AAD builder.
//! * [`Cipher::encrypt_with_nonce`](crate::crypto::Cipher::encrypt_with_nonce) / [`Cipher::decrypt_with_nonce`](crate::crypto::Cipher::decrypt_with_nonce) — AEAD
//!   with a **caller-chosen nonce** and **associated data**.
//! * [`Cipher::derive_kek`](crate::crypto::Cipher::derive_kek) — HKDF-SHA256 with a **caller-supplied salt**.
//! * [`KeySource`](crate::crypto::KeySource) — the three master-key sources (environment → file → command).
//!
//! The existing [`Cipher::encrypt`](crate::crypto::Cipher::encrypt) / [`Cipher::decrypt`](crate::crypto::Cipher::decrypt) keep their exact
//! behaviour (random nonce, empty AAD) so `vanta-proxy` and `vanta-memory` are
//! unaffected.
//!
//! # Key Derivation
//!
//! The encryption key is loaded from the `VANTADB_ENCRYPTION_KEY` environment
//! variable (or the key file / key command sources) as textual material: a
//! hex-encoded 32-byte (64 hex char) value, or a 24-word BIP-39 mnemonic
//! decoded to its 256-bit entropy (the same 32 bytes — never the BIP-39 seed
//! nor a passphrase). See [`decode_key_material`].
//!
//! * A value that decodes to exactly 32 bytes is used directly as the AES-256
//! key. This is the recommended form (a real random key, no derivation
//! needed) and keeps the original message format.
//! * A shorter value (e.g. a user passphrase) is key-stretched with
//! PBKDF2-HMAC-SHA256 (210,000 iterations — OWASP 2023 recommendation) and a
//!   per-message random 16-byte salt before use. This defeats offline brute
//!   force on leaked ciphertext, unlike the previous single-pass SHA-256.
//!
//! # Message Format
//!
//! Each encrypted message on the wire is framed as:
//! `[4-byte LE payload length][12-byte nonce][AEAD ciphertext + 16-byte tag]`
//!
//! When the key is derived via PBKDF2 the payload is prefixed with a framing
//! header so decryption knows how to reconstruct the key:
//! `[1-byte version=0x01][16-byte salt][12-byte nonce][AEAD ciphertext + 16-byte tag]`
//!
//! # Backward Compatibility
//!
//! Messages written by older versions that used a raw 32-byte key, or the old
//! single-pass SHA-256 fallback for short keys, remain decryptable: if the
//! PBKDF2-framed path fails to authenticate (or the version marker is absent),
//! decryption falls back to the legacy scheme.

use crate::config::Config;
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce as AesNonce,
};
use bip39::Mnemonic;
use rand::RngCore;
use ring::pbkdf2;
use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};

/// Key registry, nonce allocator and AAD builder for at-rest encryption
/// (ADR-0057 §D2–§D4).
pub mod registry;

pub use registry::{AadBuilder, Artifact, KeyRegistry, Nonce};

/// Length of the AES-256-GCM authentication tag.
const TAG_LEN: usize = 16;

/// Errors specific to cryptographic operations.
///
/// `#[non_exhaustive]`: the set of variants grows with the at-rest wiring
/// (ADR-0057 C-7) — adding one is additive, never breaking.
#[derive(Debug)]
#[non_exhaustive]
pub enum CryptoError {
    /// The `VANTADB_ENCRYPTION_KEY` environment variable is not set.
    KeyNotSet,
    /// The key string is malformed or cannot be decoded.
    InvalidKey(String),
    /// The ciphertext is too short or malformed.
    InvalidCiphertext(String),
    /// Decryption failed (wrong key, corrupted data, or tampered ciphertext).
    DecryptionFailed,
    /// The key **source** could not be read (missing file, wrong permissions,
    /// failing command). The payload never contains key material.
    KeySourceFailed(String),
    /// The nonce counter of the current epoch is exhausted. The caller must
    /// allocate a **new epoch** — the counter never wraps (ADR-0057 D3).
    NonceEpochExhausted,
    /// The encryption registry is malformed (bad magic, truncated, bad CRC).
    RegistryInvalid(String),
    /// The encryption registry could not be read or written.
    RegistryIo(String),
    /// No nonce epoch has been allocated for the requested artefact yet.
    NoEpoch(String),
}

impl std::fmt::Display for CryptoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CryptoError::KeyNotSet => write!(f, "VANTADB_ENCRYPTION_KEY not set"),
            CryptoError::InvalidKey(msg) => write!(f, "invalid encryption key: {msg}"),
            CryptoError::InvalidCiphertext(msg) => write!(f, "invalid ciphertext: {msg}"),
            CryptoError::DecryptionFailed => {
                write!(f, "decryption failed (wrong key or tampered ciphertext)")
            }
            CryptoError::KeySourceFailed(msg) => write!(f, "encryption key source failed: {msg}"),
            CryptoError::NonceEpochExhausted => {
                write!(f, "nonce counter exhausted for the current epoch")
            }
            CryptoError::RegistryInvalid(msg) => {
                write!(f, "invalid encryption registry: {msg}")
            }
            CryptoError::RegistryIo(msg) => {
                write!(f, "encryption registry I/O error: {msg}")
            }
            CryptoError::NoEpoch(artifact) => {
                write!(f, "no nonce epoch allocated for {artifact}")
            }
        }
    }
}

impl std::error::Error for CryptoError {}

/// Wipes a value's bytes when it goes out of scope.
///
/// The crate pins no `zeroize` dependency, so this is the local wrapper
/// ADR-0057 C-5 allows: `fill(0)` plus a `std::hint::black_box` barrier, so
/// the compiler cannot elide the wipe as dead code.
pub trait Zeroize {
    /// Overwrite the value's bytes with zeroes.
    fn zeroize(&mut self);
}

impl Zeroize for [u8] {
    fn zeroize(&mut self) {
        self.fill(0);
        // `black_box` forces the compiler to materialise the buffer, so the
        // memset above cannot be optimised away as a dead store.
        std::hint::black_box(self);
    }
}

impl Zeroize for [u8; 32] {
    fn zeroize(&mut self) {
        self.as_mut_slice().zeroize();
    }
}

impl Zeroize for Vec<u8> {
    fn zeroize(&mut self) {
        self.as_mut_slice().zeroize();
    }
}

/// A holder that wipes its contents on drop (ADR-0057 C-5).
///
/// Used for the master key and the per-artefact DEKs: their in-memory copies
/// must not outlive the process in a readable form.
#[derive(Clone)]
pub struct Zeroizing<T: Zeroize>(T);

impl<T: Zeroize> Zeroizing<T> {
    /// Wrap a value so it is wiped on drop.
    pub fn new(value: T) -> Self {
        Self(value)
    }
}

impl<T: Zeroize> std::fmt::Debug for Zeroizing<T> {
    /// Redacted: a `Debug` print must never leak key material.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Zeroizing(<redacted>)")
    }
}

impl<T: Zeroize> std::ops::Deref for Zeroizing<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Zeroize> Drop for Zeroizing<T> {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

/// Specifies how the encryption key is sourced.
///
/// The three sources are tried in a **fixed order** (ADR-0057 D2):
/// environment → key file → key command. The first one that resolves wins.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum KeySource {
    /// Read from the `VANTADB_ENCRYPTION_KEY` environment variable.
    Environment,
    /// Read from a file holding the textual key (hex, or a 24-word BIP-39
    /// mnemonic decoded to its entropy).
    ///
    /// On Unix the file must be a regular file (never a symlink) whose mode
    /// grants no group/other access (`0600`-equivalent). On Windows the check
    /// is limited to "regular file, non-empty" — ACL inspection is out of scope.
    File(std::path::PathBuf),
    /// Read from a command whose stdout is the textual key (hex, or a 24-word
    /// BIP-39 mnemonic decoded to its entropy)
    /// (KMS / secret-manager shim: `aws kms decrypt ...`).
    ///
    /// The command runs **once at open**; its output is captured into a
    /// zeroizing buffer and is never logged.
    Command(String),
}

impl KeySource {
    /// Read the raw key material from this source.
    ///
    /// The material is decoded from its textual form ([`decode_key_material`]:
    /// hex, or a BIP-39 mnemonic decoded to its entropy) and
    /// returned in a zeroizing holder. It is never logged and never included
    /// in an error message.
    pub fn read_key_material(&self) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
        match self {
            KeySource::Environment => {
                let encoded = Config::default()
                    .encryption_key
                    .ok_or(CryptoError::KeyNotSet)?;
                decode_key_material(&encoded)
            }
            KeySource::File(path) => read_key_file(path),
            KeySource::Command(cmd) => run_key_command(cmd),
        }
    }

    /// Resolve the master cipher from this source.
    ///
    /// A 32-byte material is used as the raw AES-256 key; a shorter one is a
    /// passphrase and becomes a PBKDF2-stretched key (see
    /// [`Cipher::new`]).
    pub fn read_cipher(&self) -> Result<Cipher, CryptoError> {
        let material = self.read_key_material()?;
        Ok(Cipher::new(&material))
    }
}

/// Resolve the master key from the three sources, in the fixed precedence
/// **environment → key file → key command** (ADR-0057 D2).
///
/// The environment wins because it is the historical contract; the file is
/// preferred over the command for production (a `0600` file is inspectable,
/// a KMS shim is not). The first source that resolves wins — the others are
/// not even read.
pub fn resolve_master_key(
    env_key: Option<&str>,
    key_file: Option<&std::path::Path>,
    key_cmd: Option<&str>,
) -> Result<Cipher, CryptoError> {
    let material = resolve_master_key_material(env_key, key_file, key_cmd)?;
    Ok(Cipher::new(&material))
}

/// Resolve the master key **material** from the three sources, in the fixed
/// precedence **environment → key file → key command** (ADR-0057 D2).
///
/// Unlike [`resolve_master_key`], this returns the **raw material** ([`decode_key_material`]:
/// hex, or a BIP-39 mnemonic decoded to its entropy) instead of a [`Cipher`]. The at-rest registry needs the material
/// itself: it stretches a passphrase **once** with the database salt
/// (ADR-0057 C-4), and a `Cipher` built from a passphrase has no recoverable
/// raw key (`raw_key_bytes` refuses it). The material is returned in a
/// zeroizing holder and is never logged.
///
/// # The engine's decision wins (ADR-0057 W6)
///
/// The engine resolves **one** master key for the whole process and
/// registers its decision here (see [`register_process_key`]). When it has,
/// this function returns that material — and **nothing else**: the four
/// artefacts must not disagree about which key protects the database, and
/// the engine is the only one that saw the programmatic
/// `Config::encryption_key` (ADR-0057 D2 lists the environment first, but
/// the engine's decision is the authoritative one for the at-rest path).
/// When the engine registered "no key" (a plaintext database opened with a
/// key configured), this function reports `KeyNotSet`: a plaintext database
/// is never migrated implicitly (ADR-0057 D7).
///
/// The decision is **per storage root**. When the process holds more than
/// one database, the decisions are ambiguous and the sources are used
/// instead — a process that opens two databases with two different keys is
/// outside the supported contract (one database per process).
pub fn resolve_master_key_material(
    env_key: Option<&str>,
    key_file: Option<&std::path::Path>,
    key_cmd: Option<&str>,
) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    match process_decision() {
        // The engine decided: use its material.
        Some(Some(material)) => return Ok(Zeroizing::new(material.to_vec())),
        // The engine decided "no key" (a plaintext database).
        Some(None) => return Err(CryptoError::KeyNotSet),
        // No decision (or an ambiguous one): resolve from the sources.
        None => {}
    }
    resolve_master_key_material_strict(env_key, key_file, key_cmd)
}

/// Resolve the master key material **ignoring** the process-wide
/// registration.
///
/// This is what the **engine** uses to resolve the one master key of the
/// process: it must not read back a registration of its own.
pub fn resolve_master_key_material_strict(
    env_key: Option<&str>,
    key_file: Option<&std::path::Path>,
    key_cmd: Option<&str>,
) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    if let Some(encoded) = env_key {
        return decode_key_material(encoded);
    }
    if let Some(path) = key_file {
        return read_key_file(path);
    }
    if let Some(cmd) = key_cmd {
        return run_key_command(cmd);
    }
    Err(CryptoError::KeyNotSet)
}

/// The process-wide crypto tables of the engine.
///
/// One registration per storage root (the key decision), the detection
/// record that explains it, and the live-handle bookkeeping. All three live
/// under **one** lock (FIND-1107): a registration and the purge of a closing
/// handle are then one atomic step, so a registration can never land between
/// the last-handle decrement and its purge. The tables are touched at open
/// and close only, never on a hot path.
#[derive(Default)]
struct ProcessCrypto {
    /// Monotonic source of registration generations (never reused).
    next_generation: u64,
    /// The engine's decisions, keyed by storage root:
    /// * present with a material → the engine decided "encrypted";
    /// * present without a material → the engine decided "plaintext" (the
    ///   key is ignored for that database, ADR-0057 D7).
    keys: std::collections::HashMap<std::path::PathBuf, KeyEntry>,
    /// Whether `detect_encryption_mode` saw encrypted artefacts, keyed by
    /// the storage root (FIND-585).
    detected: std::collections::HashMap<std::path::PathBuf, DetectedEntry>,
    /// Live engine handles per storage root (FIND-635).
    handles: std::collections::HashMap<std::path::PathBuf, HandleState>,
}

/// One key registration and the generation that owns it.
struct KeyEntry {
    generation: u64,
    material: Option<std::sync::Arc<Zeroizing<Vec<u8>>>>,
}

/// One detection record and the generation that owns it.
struct DetectedEntry {
    generation: u64,
    encrypted: bool,
}

/// The live handles of one storage root: the generation they are attached
/// to and how many are open.
struct HandleState {
    generation: u64,
    count: usize,
}

impl ProcessCrypto {
    /// Hand out the next generation.
    fn next_generation(&mut self) -> u64 {
        self.next_generation += 1;
        self.next_generation
    }

    /// The generation a standalone registration belongs to: the live
    /// handle's when one is open, a fresh one otherwise.
    fn registration_generation(&mut self, root: &std::path::Path) -> u64 {
        match self.handles.get(root) {
            Some(handle) => handle.generation,
            None => self.next_generation(),
        }
    }

    /// Register `root`'s key decision, under `generation` when given.
    fn register_key(
        &mut self,
        root: &std::path::Path,
        material: Option<std::sync::Arc<Zeroizing<Vec<u8>>>>,
        generation: Option<u64>,
    ) {
        let generation = match generation {
            Some(generation) => generation,
            None => self.registration_generation(root),
        };
        self.keys.insert(
            root.to_path_buf(),
            KeyEntry {
                generation,
                material,
            },
        );
    }

    /// Register `root`'s detection record, under `generation` when given.
    fn register_detected(
        &mut self,
        root: &std::path::Path,
        encrypted: bool,
        generation: Option<u64>,
    ) {
        let generation = match generation {
            Some(generation) => generation,
            None => self.registration_generation(root),
        };
        self.detected.insert(
            root.to_path_buf(),
            DetectedEntry {
                generation,
                encrypted,
            },
        );
    }

    /// Take one handle of `root`, joining the live generation when one is
    /// open.
    fn acquire(&mut self, root: &std::path::Path) -> u64 {
        if let Some(handle) = self.handles.get_mut(root) {
            handle.count += 1;
            return handle.generation;
        }
        let generation = self.next_generation();
        self.handles.insert(
            root.to_path_buf(),
            HandleState {
                generation,
                count: 1,
            },
        );
        generation
    }

    /// Release one handle of `root`; the last one purges the entries that
    /// still belong to `generation`.
    fn release(&mut self, root: &std::path::Path, generation: u64) {
        // A handle of an older generation must neither steal a refcount from
        // the live generation nor destroy its bookkeeping (FIND-1107 review).
        // Generations are only superseded once their handle entry is gone, so
        // there is nothing of the old one left to decrement.
        if self
            .handles
            .get(root)
            .is_some_and(|handle| handle.generation != generation)
        {
            return;
        }
        let last = match self.handles.get_mut(root) {
            Some(handle) if handle.count > 1 => {
                handle.count -= 1;
                false
            }
            Some(_) => true,
            // No bookkeeping left: nothing this handle owns can be purged.
            None => false,
        };
        if last {
            self.handles.remove(root);
            self.purge_generation(root, generation);
        }
    }

    /// Purge `root`'s entries **only** when they still belong to `generation`.
    ///
    /// This is the bounded purge of FIND-1107: a stale context (an older
    /// generation) never evicts a registration made after it.
    fn purge_generation(&mut self, root: &std::path::Path, generation: u64) {
        if self
            .keys
            .get(root)
            .is_some_and(|entry| entry.generation == generation)
        {
            self.keys.remove(root);
        }
        if self
            .detected
            .get(root)
            .is_some_and(|entry| entry.generation == generation)
        {
            self.detected.remove(root);
        }
    }
}

/// The process-wide crypto tables.
static PROCESS_CRYPTO: std::sync::OnceLock<parking_lot::Mutex<ProcessCrypto>> =
    std::sync::OnceLock::new();

/// The process-wide crypto tables, initialised on first use.
fn process_crypto() -> &'static parking_lot::Mutex<ProcessCrypto> {
    PROCESS_CRYPTO.get_or_init(|| parking_lot::Mutex::new(ProcessCrypto::default()))
}

/// Register the engine's decision for the storage root `root`.
///
/// `None` means "this database is plaintext": the at-rest artefacts then
/// resolve **no** key, whatever the environment holds (ADR-0057 D7 — a
/// plaintext database is never migrated implicitly).
///
/// This is the standalone form, without an [`EncryptionContext`] handle: the
/// registration joins the live handle's generation when one is open, and
/// gets a fresh generation otherwise.
pub fn register_process_key(
    root: &std::path::Path,
    material: Option<std::sync::Arc<Zeroizing<Vec<u8>>>>,
) {
    process_crypto().lock().register_key(root, material, None);
}

/// The engine's encryption decision for the storage root `root`, if one was
/// registered (FIND-585).
///
/// * `Some(Some(_))` — the engine decided "encrypt" for this database;
/// * `Some(None)` — the engine decided "plaintext" (the key is ignored,
///   ADR-0057 D7);
/// * `None` — no decision registered for this root (a standalone open, or
///   an ambiguous process).
///
/// `backend_kv_crypto_from_config` reads it so the backend **does not**
/// second-guess the engine's brand-new-database predicate with its own:
/// the `is_empty` flag it receives is a consistency guard, not a second
/// decision (FIND-585).
pub(crate) fn encryption_decision_for(
    root: &std::path::Path,
) -> Option<Option<std::sync::Arc<Zeroizing<Vec<u8>>>>> {
    process_crypto()
        .lock()
        .keys
        .get(root)
        .map(|entry| entry.material.clone())
}

/// Record whether `detect_encryption_mode` reported `Encrypted` for `root`
/// at `resolve` time.
///
/// Test-only since FIND-1107: the engine registers through
/// [`EncryptionContext`], and the remaining standalone callers are the
/// backend tests that simulate an engine verdict.
#[cfg(test)]
pub(crate) fn register_detected_mode(root: &std::path::Path, encrypted_detected: bool) {
    process_crypto()
        .lock()
        .register_detected(root, encrypted_detected, None);
}

/// Whether `resolve` detected encrypted artefacts for `root` — `None` when
/// the engine never resolved this root (a standalone open).
///
/// The decision table records *what* the engine decided; this record says
/// *why* — whether the "encrypt" verdict came from ciphertext already on
/// disk (`mode == Encrypted`) or from a brand-new-database verdict. The
/// backend needs the distinction in exactly one case: the registry is
/// deleted between `resolve` and the backend open (TOCTOU). Then
/// `decision == Some(Some)` alone cannot tell "brand new" from "registry
/// lost mid-open" — minting a fresh registry would orphan the ciphertext
/// that `resolve` just saw.
pub(crate) fn encrypted_detected_for(root: &std::path::Path) -> Option<bool> {
    process_crypto()
        .lock()
        .detected
        .get(root)
        .map(|entry| entry.encrypted)
}

/// The process-wide encryption registration of one open database (FIND-1107).
///
/// Typed owner of `root`'s entries in the process tables: it holds the
/// resolved master key (`material`), the detection verdict that explains the
/// decision (`detected`) and the `generation` that identifies its
/// registration. Handles of the same root share a generation while at least
/// one of them is open; [`Drop`] purges the entries **only when they still
/// belong to its generation**, so a stale context can never evict a newer
/// registration of the same root, and the ref-count keeps a failed
/// contending open from evicting a live handle's entries.
pub(crate) struct EncryptionContext {
    root: std::path::PathBuf,
    generation: u64,
    material: Option<std::sync::Arc<Zeroizing<Vec<u8>>>>,
    detected: Option<bool>,
}

impl EncryptionContext {
    /// Take one handle of `root`, joining the generation of the live ones.
    pub(crate) fn acquire(root: &std::path::Path) -> Self {
        let generation = process_crypto().lock().acquire(root);
        Self {
            root: root.to_path_buf(),
            generation,
            material: None,
            detected: None,
        }
    }

    /// Adopt the master key this database resolved.
    pub(crate) fn set_material(&mut self, material: Option<std::sync::Arc<Zeroizing<Vec<u8>>>>) {
        self.material = material;
    }

    /// Publish the engine's decision for this database.
    ///
    /// `encrypt` decides the key entry: `true` records the material,
    /// `false` records "plaintext" (the key is ignored, ADR-0057 D7).
    /// `detected` says whether ciphertext was on disk at resolve time: it is
    /// the reason behind the verdict, read by the TOCTOU guard.
    pub(crate) fn register(&mut self, encrypt: bool, detected: bool) {
        debug_assert!(
            self.material.is_some() || !encrypt,
            "an 'encrypted' decision needs the resolved material"
        );
        let mut state = process_crypto().lock();
        let material = if encrypt { self.material.clone() } else { None };
        state.register_key(&self.root, material, Some(self.generation));
        state.register_detected(&self.root, detected, Some(self.generation));
        self.detected = Some(detected);
    }

    /// Re-confirm the key decision after the backend open.
    ///
    /// The detection record is deliberately left untouched: it explains the
    /// *resolve*-time detection, and the backend may have just created the
    /// registry of a brand-new database (which must not turn into "ciphertext
    /// was on disk" for the TOCTOU guard).
    pub(crate) fn refresh(&mut self) {
        let mut state = process_crypto().lock();
        // Only re-confirm a registration this context still owns: a stale
        // context must not overwrite a newer registration (the same bounded
        // rule as the purge).
        if state.keys.get(&self.root).map(|entry| entry.generation) != Some(self.generation) {
            return;
        }
        state.register_key(&self.root, self.material.clone(), Some(self.generation));
        debug_assert!(
            state.detected.get(&self.root).is_none_or(|entry| {
                entry.generation != self.generation || Some(entry.encrypted) == self.detected
            }),
            "this context's detection record and the table must agree"
        );
    }

    /// The master key material, if one resolved.
    pub(crate) fn material(&self) -> Option<&std::sync::Arc<Zeroizing<Vec<u8>>>> {
        self.material.as_ref()
    }
}

impl Drop for EncryptionContext {
    fn drop(&mut self) {
        process_crypto().lock().release(&self.root, self.generation);
    }
}

/// The former name of [`EncryptionContext`].
///
/// Kept because the engine's field (`StorageEngine::_crypto_guard`) is typed
/// with it and lives outside this module's zone.
pub(crate) type ProcessCryptoGuard = EncryptionContext;

/// The decision of the process, when it is unambiguous.
///
/// `None` — no decision, or more than one database in the process: the
/// sources are used. `Some(None)` — the engine decided "plaintext".
/// `Some(Some(material))` — the engine's material.
fn process_decision() -> Option<Option<std::sync::Arc<Zeroizing<Vec<u8>>>>> {
    let state = process_crypto().lock();
    if state.keys.len() != 1 {
        // No decision, or an ambiguous one (several databases in the
        // process): the sources decide.
        return None;
    }
    state
        .keys
        .values()
        .next()
        .map(|entry| entry.material.clone())
}

/// Read the textual master key from a file, enforcing the Unix permission rules
/// (ADR-0057 D2): regular file, never a symlink, `0600`-equivalent mode.
///
/// The file holds hex, or a 24-word BIP-39 mnemonic ([`decode_key_material`]).
/// The material is returned in a zeroizing holder.
///
/// `pub(crate)` so `vanta-cli encryption rotate --new-key-file` applies the
/// same policy to the **new** key as to the current one (FIND-587 R-2).
pub(crate) fn read_key_file(path: &std::path::Path) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let meta = std::fs::symlink_metadata(path).map_err(|e| {
            CryptoError::KeySourceFailed(format!("key file {}: {e}", path.display()))
        })?;
        if meta.file_type().is_symlink() {
            return Err(CryptoError::KeySourceFailed(format!(
                "key file {} is a symlink; refusing to follow it",
                path.display()
            )));
        }
        if !meta.is_file() {
            return Err(CryptoError::KeySourceFailed(format!(
                "key file {} is not a regular file",
                path.display()
            )));
        }
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(CryptoError::KeySourceFailed(format!(
                "key file {} is accessible by group or other; restrict it to 0600",
                path.display()
            )));
        }
    }
    #[cfg(not(unix))]
    {
        let meta = std::fs::metadata(path).map_err(|e| {
            CryptoError::KeySourceFailed(format!("key file {}: {e}", path.display()))
        })?;
        if !meta.is_file() {
            return Err(CryptoError::KeySourceFailed(format!(
                "key file {} is not a regular file",
                path.display()
            )));
        }
    }
    let bytes =
        Zeroizing::new(std::fs::read(path).map_err(|e| {
            CryptoError::KeySourceFailed(format!("key file {}: {e}", path.display()))
        })?);
    let text = std::str::from_utf8(&bytes).map_err(|e| {
        CryptoError::KeySourceFailed(format!("key file {} is not UTF-8: {e}", path.display()))
    })?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(CryptoError::KeySourceFailed(format!(
            "key file {} is empty",
            path.display()
        )));
    }
    decode_key_material(trimmed)
        .map_err(|e| CryptoError::KeySourceFailed(format!("key file {}: {e}", path.display())))
}

/// Run a key command through the platform shell and decode its stdout.
///
/// The command comes from the operator's own environment, so the shell is the
/// expected execution context (`aws kms decrypt --key-id ...`). Its stdout is
/// captured into a zeroizing buffer and **never logged**; a failing command
/// reports only its exit status. The output is hex or a 24-word BIP-39
/// mnemonic ([`decode_key_material`]).
fn run_key_command(cmd: &str) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    let output = run_shell(cmd)
        .map_err(|e| CryptoError::KeySourceFailed(format!("key command could not run: {e}")))?;
    if !output.status.success() {
        return Err(CryptoError::KeySourceFailed(format!(
            "key command exited with status {}",
            output.status
        )));
    }
    let stdout = Zeroizing::new(output.stdout);
    let text = String::from_utf8_lossy(&stdout);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(CryptoError::KeySourceFailed(
            "key command produced no output".into(),
        ));
    }
    decode_key_material(trimmed).map_err(|e| {
        CryptoError::KeySourceFailed(format!("key command output is not a valid key: {e}"))
    })
}

/// Execute a command line through the platform shell.
fn run_shell(cmd: &str) -> std::io::Result<std::process::Output> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd").args(["/C", cmd]).output()
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("sh").args(["-c", cmd]).output()
    }
}

/// Configuration for storage-layer encryption.
///
/// The three sources are tried in the fixed order of ADR-0057 D2:
/// environment → key file → key command.
#[derive(Debug, Clone, Default)]
pub struct EncryptionConfig {
    /// Source 1 — the `VANTADB_ENCRYPTION_KEY` environment variable (hex, or a
    /// 24-word BIP-39 mnemonic).
    /// `None` means "read the environment variable".
    pub env_key: Option<String>,
    /// Source 2 — a file holding the textual master key (hex, or a 24-word
    /// BIP-39 mnemonic).
    pub key_file: Option<std::path::PathBuf>,
    /// Source 3 — a command whose stdout is the textual master key (hex, or a
    /// 24-word BIP-39 mnemonic).
    pub key_cmd: Option<String>,
}

impl EncryptionConfig {
    /// Resolve the cipher from this configuration.
    ///
    /// When [`EncryptionConfig::env_key`] is `None` the
    /// `VANTADB_ENCRYPTION_KEY` environment variable is used (the historical
    /// contract); the file and the command are the fallbacks.
    pub fn resolve_cipher(&self) -> Result<Cipher, CryptoError> {
        let env_key = self
            .env_key
            .clone()
            .or_else(|| Config::default().encryption_key);
        resolve_master_key(
            env_key.as_deref(),
            self.key_file.as_deref(),
            self.key_cmd.as_deref(),
        )
    }
}

/// Attributes of the PBKDF2 key-stretching scheme used for short keys.
///
/// The version marker is the first byte of a derived-key message and lets
/// decryption distinguish it from a legacy message produced by older versions.
const KDF_FRAME_VERSION: u8 = 0x01;
/// PBKDF2 salt length in bytes (16 = 128-bit salt).
const KDF_SALT_LEN: usize = 16;
/// PBKDF2-HMAC-SHA256 iteration count (OWASP 2023 recommendation for SHA-256).
pub(crate) const KDF_ITERATIONS: u32 = 210_000;
/// `[version(1)][salt(16)][nonce(12)][tag(16)]` — minimum length of a
/// PBKDF2-framed message (empty plaintext).
const KDF_FRAME_MIN: usize = 1 + KDF_SALT_LEN + 12 + 16;

/// Upper bound on a single encrypted frame length (plaintext + nonce + tag).
///
/// The reader trusts a 4-byte LE length from the wire; without a bound a
/// corrupt/hostile header could ask for an allocation of up to `u32::MAX`
/// (4 GiB) and OOM the process. Frames are written only by
/// [`EncryptionStream::write`], which holds one chunk per frame — realistic
/// sizes are far below this. 512 MiB is 8× the practical maximum and safely
/// rejects forged lengths before allocation.
///
/// This is separate from [`KDF_FRAME_MIN`] which is a *minimum* for the
/// PBKDF2-framed payload.
const MAX_FRAME_LEN: usize = 512 * 1024 * 1024;

/// HKDF salt for namespace envelope key derivation (VER-03).
///
/// Domain-separates derived namespace keys from the at-rest storage key usage
/// (same primitive, different purpose).
const NS_ENVELOPE_SALT: &[u8] = b"vanta-namespace-envelope-v1";
/// HKDF info marker prefixed to the namespace in the derivation.
const NS_ENVELOPE_INFO: &[u8] = b"ns";
/// HKDF info marker of the at-rest key-encryption key (ADR-0057 D2).
///
/// Domain-separates the KEK from the namespace envelopes and from the DEK
/// wrapping, so no two derivations in the crate can collide.
const KEK_INFO: &[u8] = b"vanta-kek-v1";

/// 32-byte OKM marker for [`Cipher::derive_namespace`]
/// (`ring::hkdf::KeyType`; ring does not implement it for `usize`).
struct Aes256KeyType;

impl ring::hkdf::KeyType for Aes256KeyType {
    fn len(&self) -> usize {
        32
    }
}

/// AES-256-GCM cipher wrapping [`Aes256Gcm`] with a 12-byte nonce.
///
/// Each encryption generates a fresh random nonce from the OS CSPRNG
/// via `rand::rng()` (thread-local CSPRNG, same entropy source the removed
/// `AeadCore::generate_nonce` used).
///
/// The key material lives in a [`Zeroizing`] holder, so it is wiped when the
/// cipher is dropped (ADR-0057 C-5). The cipher stays **immutable and
/// stateless**: it holds no counter, no epoch and no mutable field.
#[derive(Clone)]
pub struct Cipher {
    /// Raw 32-byte AES key. `Some` when the caller supplied exactly 32 bytes;
    /// the legacy `[nonce][ct+tag]` framing is used, unchanged from v0.4.
    raw_key: Option<Zeroizing<[u8; 32]>>,
    /// Passphrase to key-stretch via PBKDF2. `Some` when the caller supplied a
    /// short key (fewer than 32 bytes); messages are PBKDF2-framed.
    password: Option<Zeroizing<Vec<u8>>>,
}

impl std::fmt::Debug for Cipher {
    /// Redacted: a `Debug` print must never leak the key material.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cipher")
            .field(
                "key",
                &if self.raw_key.is_some() {
                    "raw-32-bytes"
                } else {
                    "passphrase"
                },
            )
            .finish()
    }
}

impl Cipher {
    /// Create a new cipher from a raw key byte slice.
    ///
    /// A 32-byte key is used directly (recommended — a real random key needs
    /// no derivation). Any other length is treated as a passphrase and
    /// key-stretched with PBKDF2-HMAC-SHA256 (210,000 iterations) plus a random
    /// per-message salt to resist offline brute force.
    pub fn new(key: &[u8]) -> Self {
        if key.len() == 32 {
            let mut k = [0u8; 32];
            k.copy_from_slice(key);
            let raw_key = Zeroizing::new(k);
            k.zeroize();
            Self {
                raw_key: Some(raw_key),
                password: None,
            }
        } else {
            Self {
                raw_key: None,
                password: Some(Zeroizing::new(key.to_vec())),
            }
        }
    }

    /// Load the key from the `VANTADB_ENCRYPTION_KEY` environment variable.
    ///
    /// Accepts the same textual forms as every other key source
    /// ([`decode_key_material`]): a hex-encoded key, or a 24-word BIP-39
    /// mnemonic decoded to its entropy.
    pub fn from_env() -> Result<Self, CryptoError> {
        let encoded = Config::default()
            .encryption_key
            .ok_or(CryptoError::KeyNotSet)?;
        let key = decode_key_material(&encoded)?;
        Ok(Self::new(&key))
    }

    /// Derive a per-namespace cipher from this master cipher (VER-03).
    ///
    /// `key(namespace, version) = HKDF-SHA256(IKM = master, salt =
    /// `NS_ENVELOPE_SALT`, info = "ns" ‖ namespace ‖ [version])`.
    /// Namespace and version participate in the key: a blob re-labelled with
    /// another namespace or version does not authenticate.
    ///
    /// # Errors
    ///
    /// [`CryptoError::InvalidKey`] when this master is not a raw 32-byte key
    /// (a passphrase has no stable raw key to derive from). Callers must
    /// degrade explicitly — never silently.
    pub fn derive_namespace(&self, namespace: &str, version: u8) -> Result<Self, CryptoError> {
        let master = self.raw_key.as_ref().ok_or_else(|| {
            CryptoError::InvalidKey(
                "namespace key derivation requires a raw 32-byte key \
                 (passphrase keys are not supported)"
                    .into(),
            )
        })?;
        let salt = ring::hkdf::Salt::new(ring::hkdf::HKDF_SHA256, NS_ENVELOPE_SALT);
        let prk = salt.extract(&master[..]);
        let info: [&[u8]; 3] = [NS_ENVELOPE_INFO, namespace.as_bytes(), &[version]];
        let okm = prk
            .expand(&info, Aes256KeyType)
            .map_err(|_| CryptoError::InvalidKey("HKDF expand failed".into()))?;
        let mut key = [0u8; 32];
        okm.fill(&mut key)
            .map_err(|_| CryptoError::InvalidKey("HKDF fill failed".into()))?;
        let derived = Self::new(&key);
        key.zeroize();
        Ok(derived)
    }

    /// Derive the **key-encryption key** (KEK) of a database (ADR-0057 D2).
    ///
    /// `KEK = HKDF-SHA256(IKM = master, salt = db_salt, info = "vanta-kek-v1" ‖ key_version)`.
    ///
    /// The salt is **caller-supplied** (the database salt) — unlike
    /// [`Cipher::derive_namespace`], whose salt is fixed — so one master key
    /// can protect several databases without sharing a KEK. The key version
    /// participates in the derivation, so a rotation produces a different KEK.
    ///
    /// # Errors
    ///
    /// [`CryptoError::InvalidKey`] when this master is not a raw 32-byte key
    /// (a passphrase has no stable raw key to derive from).
    pub fn derive_kek(&self, salt: &[u8], key_version: u8) -> Result<Self, CryptoError> {
        let master = self.raw_key.as_ref().ok_or_else(|| {
            CryptoError::InvalidKey(
                "KEK derivation requires a raw 32-byte key \
                 (passphrase keys are not supported)"
                    .into(),
            )
        })?;
        let hkdf_salt = ring::hkdf::Salt::new(ring::hkdf::HKDF_SHA256, salt);
        let prk = hkdf_salt.extract(&master[..]);
        let info: [&[u8]; 2] = [KEK_INFO, &[key_version]];
        let okm = prk
            .expand(&info, Aes256KeyType)
            .map_err(|_| CryptoError::InvalidKey("HKDF expand failed".into()))?;
        let mut key = [0u8; 32];
        okm.fill(&mut key)
            .map_err(|_| CryptoError::InvalidKey("HKDF fill failed".into()))?;
        let derived = Self::new(&key);
        key.zeroize();
        Ok(derived)
    }

    /// The raw 32-byte master key (ADR-0057 C-4).
    ///
    /// The returned copy lives in a [`Zeroizing`] holder and is wiped on drop.
    ///
    /// # Errors
    ///
    /// [`CryptoError::InvalidKey`] for a passphrase cipher: a passphrase has no
    /// stable raw key, so the caller must stretch it first (the at-rest path
    /// stretches it **once** with the database salt).
    pub fn raw_key_bytes(&self) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
        let raw = self.raw_key.as_ref().ok_or_else(|| {
            CryptoError::InvalidKey(
                "raw key access requires a raw 32-byte key \
                 (passphrase keys are not supported)"
                    .into(),
            )
        })?;
        Ok(Zeroizing::new(**raw))
    }

    /// Encrypt `plaintext` with a **caller-chosen nonce** and associated data.
    ///
    /// Returns `ciphertext ‖ AEAD tag (16 bytes)`. The caller owns the nonce:
    /// it must be unique per key (ADR-0057 D3) — the registry's allocator
    /// provides it.
    ///
    /// # Errors
    ///
    /// [`CryptoError::InvalidKey`] for a passphrase cipher: the passphrase
    /// framing (per-message salt) is incompatible with a caller-chosen nonce.
    /// Use a raw 32-byte key, or stretch the passphrase once with
    /// [`registry::KeyRegistry`].
    pub fn encrypt_with_nonce(
        &self,
        nonce: &[u8; 12],
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let raw = self.raw_key.as_ref().ok_or_else(|| {
            CryptoError::InvalidKey(
                "caller-chosen nonce encryption requires a raw 32-byte key \
                 (passphrase keys are not supported)"
                    .into(),
            )
        })?;
        let inner = cipher_from_raw(raw);
        inner
            .encrypt(
                &AesNonce::from(*nonce),
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| CryptoError::InvalidCiphertext("AES-256-GCM encryption failed".into()))
    }

    /// Decrypt a ciphertext produced by [`Cipher::encrypt_with_nonce`].
    ///
    /// `ciphertext` is `ciphertext ‖ AEAD tag (16 bytes)`. The AAD must be
    /// **byte-identical** to the one used to encrypt: a different AAD fails
    /// authentication (that is the point — the AAD binds a ciphertext to its
    /// slot, see ADR-0057 D4).
    ///
    /// # Errors
    ///
    /// [`CryptoError::DecryptionFailed`] when the tag does not authenticate —
    /// wrong key **or** tampered ciphertext, which a single AEAD tag cannot
    /// tell apart. [`CryptoError::InvalidCiphertext`] when the input is
    /// shorter than the tag.
    pub fn decrypt_with_nonce(
        &self,
        nonce: &[u8; 12],
        ciphertext: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let raw = self.raw_key.as_ref().ok_or_else(|| {
            CryptoError::InvalidKey(
                "caller-chosen nonce decryption requires a raw 32-byte key \
                 (passphrase keys are not supported)"
                    .into(),
            )
        })?;
        if ciphertext.len() < TAG_LEN {
            return Err(CryptoError::InvalidCiphertext(format!(
                "ciphertext shorter than the {TAG_LEN}-byte AEAD tag"
            )));
        }
        let inner = cipher_from_raw(raw);
        inner
            .decrypt(
                &AesNonce::from(*nonce),
                Payload {
                    msg: ciphertext,
                    aad,
                },
            )
            .map_err(|_| CryptoError::DecryptionFailed)
    }

    /// Encrypt `plaintext` with a fresh random 12-byte nonce.
    ///
    /// Returns `[nonce (12 bytes) || ciphertext + AEAD tag (16 bytes)]` for
    /// raw 32-byte keys, or
    /// `[version (1) || salt (16) || nonce (12) || ciphertext + tag]` for
    /// PBKDF2-derived keys.
    ///
    /// # Infallibility
    ///
    /// This method does **not** return `Result` because AEAD encryption with a
    /// validly constructed cipher and a fresh random nonce can only fail on
    /// out-of-memory — the same class of failure as [`Vec::push`] or
    /// [`Vec::extend_from_slice`]. The underlying [`Aead::encrypt`] call from
    /// RustCrypto's `aes-gcm` crate guarantees this: with correct parameters,
    /// encryption is a pure computation that cannot produce an "error" in the
    /// cryptographic sense (see [RustCRepo/aead#100]).
    ///
    /// If OOM occurs, the process is irrecoverable regardless of how we handle
    /// it — unwinding will abort in most configurations. Callers who need a
    /// fallible interface should use [`EncryptionStream`], which wraps this
    /// call into [`io::Result`] at the stream boundary.
    // INVARIANT (B2b, cat. (b)): the expects below cannot fail (RustCrypto
    // infallibility guarantee; `Cipher` holds exactly one of raw_key/password).
    #[allow(clippy::expect_used)]
    pub fn encrypt(&self, plaintext: &[u8]) -> Vec<u8> {
        // aead 0.6 removed `AeadCore::generate_nonce`: fill from the OS CSPRNG
        // directly (same source `Generate` would use) via rand 0.9.
        let mut nonce_bytes = [0u8; 12];
        rand::rng().fill_bytes(&mut nonce_bytes);
        let nonce = AesNonce::from(nonce_bytes);
        match &self.raw_key {
            Some(raw) => {
                let inner = cipher_from_raw(raw);
                let ciphertext = inner
                    // INVARIANT (B2b, cat. (b)): AES-256-GCM encryption is
                    // infallible per RustCrypto guarantee (only decryption fails).
                    .encrypt(&nonce, plaintext)
                    .expect("AES-256-GCM encryption is infallible per RustCrypto guarantee");
                let mut out = Vec::with_capacity(12 + ciphertext.len());
                out.extend_from_slice(nonce.as_slice());
                out.extend_from_slice(&ciphertext);
                out
            }
            None => {
                // INVARIANT (B2b, cat. (b)): `Cipher` holds exactly one of
                // `raw_key`/`password` by construction, so `None` here means
                // `raw_key` is `None` and `password` is `Some`.
                let password = self
                    .password
                    .as_deref()
                    .expect("Cipher holds exactly one of raw_key/password");
                // Per-message random salt defeats precomputed rainbow tables for
                // a short passphrase.
                let mut salt = [0u8; KDF_SALT_LEN];
                rand::rng().fill_bytes(&mut salt);
                let inner = derive_from_password(password, &salt);
                let ciphertext = inner
                    // INVARIANT (B2b, cat. (b)): same RustCrypto infallibility
                    // guarantee as the raw-key arm above.
                    .encrypt(&nonce, plaintext)
                    .expect("AES-256-GCM encryption is infallible per RustCrypto guarantee");
                let mut out = Vec::with_capacity(KDF_FRAME_MIN - 16 + ciphertext.len());
                out.push(KDF_FRAME_VERSION);
                out.extend_from_slice(&salt);
                out.extend_from_slice(nonce.as_slice());
                out.extend_from_slice(&ciphertext);
                out
            }
        }
    }

    /// Decrypt data previously produced by [`Cipher::encrypt`].
    ///
    /// Accepts both the current PBKDF2-framed format and the legacy formats
    /// produced by older versions (raw 32-byte key framing and the old
    /// SHA-256 fallback for short keys). Returns [`CryptoError::DecryptionFailed`]
    /// if no scheme authenticates.
    pub fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.try_decrypt(data).ok_or(CryptoError::DecryptionFailed)
    }

    fn try_decrypt(&self, data: &[u8]) -> Option<Vec<u8>> {
        match &self.raw_key {
            Some(raw) => decrypt_legacy(data, raw),
            None => {
                let password = self.password.as_deref()?;
                // Try the current PBKDF2-framed format first.
                if data.len() >= KDF_FRAME_MIN && data[0] == KDF_FRAME_VERSION {
                    let (header, body) = data.split_at(1 + KDF_SALT_LEN);
                    let salt = &header[1..];
                    let inner = derive_from_password(password, salt);
                    let (nonce_bytes, ciphertext) = body.split_at(12);
                    let nonce_array: [u8; 12] = nonce_bytes.try_into().ok()?;
                    if let Ok(pt) = inner.decrypt(&AesNonce::from(nonce_array), ciphertext) {
                        return Some(pt);
                    }
                    // Fall through: a legacy message whose first nonce byte
                    // coincides with the version marker (1/256) will not
                    // authenticate as a PBKDF2 frame — try legacy.
                }
                // Legacy formats: a raw 32-byte key honored directly, or the
                // old single-pass SHA-256 fallback for short keys.
                let mut legacy_raw: [u8; 32] = Sha256::digest(password).into();
                let out = decrypt_legacy(data, &legacy_raw);
                legacy_raw.zeroize();
                out
            }
        }
    }
}

/// Build an AES-256-GCM cipher from a raw 32-byte key.
// INVARIANT (B2b, cat. (b)): a 32-byte key always satisfies AES-256's length.
#[allow(clippy::expect_used)]
fn cipher_from_raw(key: &[u8; 32]) -> Aes256Gcm {
    // INVARIANT (B2b, cat. (b)): 32-byte key always satisfies AES-256 length.
    Aes256Gcm::new_from_slice(key)
        .expect("Aes256Gcm::new_from_slice with a 32-byte key cannot fail")
}

/// Key-stretch a passphrase via PBKDF2-HMAC-SHA256 into a 32-byte AES key.
// INVARIANT (B2b, cat. (b)): `KDF_ITERATIONS` is a non-zero const.
#[allow(clippy::expect_used)]
fn derive_from_password(password: &[u8], salt: &[u8]) -> Aes256Gcm {
    let mut key = [0u8; 32];
    // INVARIANT (B2b, cat. (b)): `KDF_ITERATIONS` is a non-zero const.
    let iterations = std::num::NonZeroU32::new(KDF_ITERATIONS).expect("KDF_ITERATIONS is non-zero");
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        iterations,
        salt,
        password,
        &mut key,
    );
    let cipher = cipher_from_raw(&key);
    key.zeroize();
    cipher
}

/// Decrypt a legacy (or raw-key) message `[nonce(12)][ct + tag]`.
fn decrypt_legacy(data: &[u8], key: &[u8; 32]) -> Option<Vec<u8>> {
    if data.len() < 12 + 16 {
        return None;
    }
    let inner = Aes256Gcm::new_from_slice(key).ok()?;
    let (nonce_bytes, ciphertext) = data.split_at(12);
    let nonce_array: [u8; 12] = nonce_bytes.try_into().ok()?;
    inner.decrypt(&AesNonce::from(nonce_array), ciphertext).ok()
}

/// A transparent Read/Write wrapper that encrypts data on write and decrypts
/// on read using a framing protocol.
///
/// # Wire Format
///
/// Each frame written to the inner stream:
/// `[4-byte LE payload length][12-byte nonce][ciphertext + 16-byte AEAD tag]`
///
/// The reader reads one frame at a time and caches partial results for
/// subsequent `read` calls.
///
/// # Deprecated
///
/// ADR-0057 C-6: this framing expresses **no AAD, no slot and no epoch**, so
/// it cannot be used for at-rest encryption — a ciphertext moved to another
/// position would still authenticate. The at-rest path uses the per-artefact
/// envelope built on [`Cipher::encrypt_with_nonce`] plus the AAD builder
/// ([`registry::AadBuilder`]). The type is kept (not removed) because
/// `storage::vfile` still exposes it; it will be retired with the VantaFile
/// wave.
#[deprecated(
    since = "0.9.1",
    note = "ADR-0057 C-6: the framing has no AAD/slot/epoch; use Cipher::encrypt_with_nonce with a registry::AadBuilder for at-rest encryption"
)]
pub struct EncryptionStream<S> {
    inner: S,
    cipher: Cipher,
    read_buf: Vec<u8>,
    read_pos: usize,
}

// The deprecated stream still implements its own contract; the allow is
// scoped to these impls (ADR-0057 C-6 keeps the type until the VantaFile wave).
#[allow(deprecated)]
impl<S> EncryptionStream<S> {
    /// Wrap an existing stream with the given cipher.
    pub fn new(inner: S, cipher: Cipher) -> Self {
        Self {
            inner,
            cipher,
            read_buf: Vec::new(),
            read_pos: 0,
        }
    }

    /// Borrow the inner stream.
    pub fn get_ref(&self) -> &S {
        &self.inner
    }

    /// Mutably borrow the inner stream.
    pub fn get_mut(&mut self) -> &mut S {
        &mut self.inner
    }

    /// Consume the wrapper and return the inner stream.
    pub fn into_inner(self) -> S {
        self.inner
    }
}

#[allow(deprecated)]
impl<S: Read + Write> Write for EncryptionStream<S> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let encrypted = self.cipher.encrypt(buf);
        let len_bytes = (encrypted.len() as u32).to_le_bytes();
        self.inner.write_all(&len_bytes)?;
        self.inner.write_all(&encrypted)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[allow(deprecated)]
impl<S: Read + Write> Read for EncryptionStream<S> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.read_pos >= self.read_buf.len() {
            let mut len_buf = [0u8; 4];
            if let Err(e) = self.inner.read_exact(&mut len_buf) {
                return if e.kind() == io::ErrorKind::UnexpectedEof {
                    Ok(0)
                } else {
                    Err(e)
                };
            }
            let frame_len = u32::from_le_bytes(len_buf) as usize;
            if frame_len > MAX_FRAME_LEN {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    CryptoError::InvalidCiphertext(format!(
                        "frame length {frame_len} exceeds limit {MAX_FRAME_LEN}"
                    )),
                ));
            }
            let mut frame = vec![0u8; frame_len];
            self.inner.read_exact(&mut frame)?;
            self.read_buf = self
                .cipher
                .decrypt(&frame)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            self.read_pos = 0;
        }
        let avail = self.read_buf.len() - self.read_pos;
        let n = avail.min(buf.len());
        buf[..n].copy_from_slice(&self.read_buf[self.read_pos..self.read_pos + n]);
        self.read_pos += n;
        Ok(n)
    }
}

/// Decode a hex string into bytes.
///
/// Accepts an optional `0x` prefix. Returns an error on invalid hex characters
/// or odd length. Operates on BYTES (`chunks_exact(2)`) — a multibyte UTF-8
/// key at an even offset degrades to `InvalidKey`, never a char-boundary
/// panic at startup (F-01 hardening; env-fed input).
pub(crate) fn decode_hex(s: &str) -> Result<Vec<u8>, CryptoError> {
    let s = s.trim();
    let s = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    let bytes = s.as_bytes();
    if bytes.len() % 2 != 0 {
        return Err(CryptoError::InvalidKey(
            "hex string must have an even number of characters".into(),
        ));
    }
    bytes
        .chunks_exact(2)
        .enumerate()
        .map(|(i, pair)| {
            let offset = i * 2;
            let chunk = std::str::from_utf8(pair).map_err(|_| {
                CryptoError::InvalidKey(format!("invalid hex at position {offset}"))
            })?;
            u8::from_str_radix(chunk, 16).map_err(|e| {
                CryptoError::InvalidKey(format!("invalid hex at position {offset}: {e}"))
            })
        })
        .collect()
}

/// Decode textual master-key material into the raw key bytes.
///
/// This is the **single** decoder for every key source (environment, key
/// file, key command, stdin, [`Cipher::from_env`]): the accepted spellings
/// must never diverge between paths.
///
/// * **Hex** (always): 32-byte keys are 64 hex chars; an optional `0x` prefix
///   and surrounding whitespace are accepted (see [`decode_hex`]).
/// * **BIP-39 mnemonic**: a 24-word English phrase is decoded to its
///   **entropy** (256 bits = the same 32 bytes as the equivalent hex) — never
///   to its BIP-39 seed and never as a passphrase. `Mnemonic::parse`
///   normalizes NFKD. The optional BIP-39 passphrase is deliberately
///   unsupported: it only enters through `Mnemonic::to_seed`, which applies
///   PBKDF2 and would produce a different key, silently opening a different
///   database. 12/15/18/21-word phrases are rejected: their entropy
///   (16/20/24/28 bytes) is shorter than a key and [`Cipher::new`] would
///   PBKDF2-stretch it as a passphrase.
///
/// # Errors
///
/// [`CryptoError::InvalidKey`] when the input is neither hex nor a supported
/// mnemonic. The error never carries the input: it is key material (same rule
/// as the command source, `key_from_command_reads_stdout_and_never_logs_it`).
pub(crate) fn decode_key_material(s: &str) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    let trimmed = s.trim();
    if let Ok(bytes) = decode_hex(trimmed) {
        // `decode_hex("")` and `decode_hex("0x")` are `Ok(vec![])`: empty key
        // material would reach `Cipher::new` as an empty PBKDF2 passphrase.
        // Empty is never valid key material.
        if bytes.is_empty() {
            return Err(CryptoError::InvalidKey(
                "empty key material: provide a hex key or a 24-word BIP-39 mnemonic".into(),
            ));
        }
        return Ok(Zeroizing::new(bytes));
    }
    // BIP-39: the phrase is the SAME key in another spelling. Decode it to
    // its ENTROPY, never to its seed and never as a passphrase
    // (docs/dev/research/find-647-mnemonic.md).
    let words = trimmed.split_whitespace().count();
    match words {
        // 16/20/24/28 bytes of entropy would be stretched by `Cipher::new`
        // as a passphrase: a different key, silently.
        12 | 15 | 18 | 21 => {
            return Err(CryptoError::InvalidKey(format!(
                "a BIP-39 mnemonic master key must be 24 words (256-bit): {words} words \
                 decode to fewer than 32 bytes, which would be stretched as a passphrase"
            )))
        }
        // A passphrase is a second argument of BIP-39, not part of the
        // phrase: reject it explicitly, never truncate to the first 24 words.
        n if n > 24 => {
            return Err(CryptoError::InvalidKey(
                "a BIP-39 mnemonic master key must be exactly 24 words: a mnemonic \
                 followed by a passphrase is not supported (the phrase is key \
                 material, not a seed)"
                    .into(),
            ))
        }
        _ => {}
    }
    let mnemonic = Mnemonic::parse(trimmed).map_err(|_| {
        // The crate error is dropped and the input is never echoed: it is
        // key material (same rule as the command source).
        CryptoError::InvalidKey(
            "not a hex key nor a valid BIP-39 mnemonic (24 words, English wordlist)".into(),
        )
    })?;
    let entropy = Zeroizing::new(mnemonic.to_entropy());
    if entropy.len() != 32 {
        // Defensive: 24 valid words always decode to 32 bytes.
        return Err(CryptoError::InvalidKey(
            "a BIP-39 mnemonic master key must decode to 32 bytes".into(),
        ));
    }
    Ok(entropy)
}

/// Summary returned by [`verify_registry_key`] without holding any registry
/// handle open or modifying on-disk state.
///
/// FIND-934: this struct and [`verify_registry_key`] are gated on `cli` because
/// their only consumer is `cli_handlers::encryption::verify_key_with_reader`,
/// which lives behind `cli`; the module is already behind `encryption`, so the
/// effective condition is `cli + encryption`. Ungated, building `encryption`
/// alone (`cargo clippy -p vanta-memory --all-features` pulls
/// `vantadb/encryption` through `erasure` but not `vantadb/cli`) leaves both
/// items with no caller - real `dead_code` in that combination, masked in CI
/// only because workspace builds unify `cli` in.
#[cfg(feature = "cli")]
pub(crate) struct VerifiedRegistryInfo {
    pub(crate) key_version: u8,
    pub(crate) artifacts: Vec<&'static str>,
}

/// Map a database-level [`CryptoError`] onto the crate [`Error`](crate::error::Error)
/// surface (ADR-0057 D6). Shared between engine startup and `verify-key` so a
/// wrong key or corrupted registry yields identical errors everywhere.
pub(crate) fn map_database_crypto_error(err: CryptoError) -> crate::error::Error {
    match err {
        CryptoError::DecryptionFailed => crate::error::Error::EncryptionKeyRejected {
            artifact: "database".to_string(),
        },
        CryptoError::RegistryInvalid(detail) => crate::error::Error::EncryptionCorrupt {
            artifact: "database".to_string(),
            detail,
        },
        other => crate::error::Error::generic_error(format!("Encryption error: {other}")),
    }
}

/// Verify `key_material` against the existing `encryption.registry` under
/// `data_dir` without acquiring `.vanta.lock`, creating a registry, or writing
/// any bytes to disk (FIND-646).
///
/// FIND-934: gated on `cli`, the same condition as its only caller - see
/// [`VerifiedRegistryInfo`].
#[cfg(feature = "cli")]
pub(crate) fn verify_registry_key(
    data_dir: &std::path::Path,
    key_material: &[u8],
) -> crate::error::Result<VerifiedRegistryInfo> {
    let registry = registry::KeyRegistry::open_existing(data_dir, key_material)
        .map_err(map_database_crypto_error)?;
    let key_version = registry.key_version();
    let artifacts = registry
        .artifacts()
        .into_iter()
        .map(|a| a.as_str())
        .collect();
    Ok(VerifiedRegistryInfo {
        key_version,
        artifacts,
    })
}

#[cfg(test)]
#[allow(deprecated)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read, Write};

    #[test]
    fn test_encode_decode_hex() {
        let hex_str = "a1b2c3d4e5f6789012345678abcdef0123456789abcdef0123456789abcdef01";
        assert_eq!(hex_str.len(), 64);
        let decoded = decode_hex(hex_str).unwrap();
        assert_eq!(decoded.len(), 32);
        let re_encoded: String = decoded.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(re_encoded, hex_str);
    }

    #[test]
    fn test_decode_hex_with_0x_prefix() {
        let hex_str = "0xa1b2c3d4e5f6789012345678abcdef0123456789abcdef0123456789abcdef01";
        let decoded = decode_hex(hex_str).unwrap();
        assert_eq!(decoded.len(), 32);
    }

    #[test]
    fn test_decode_hex_odd_length() {
        let result = decode_hex("abc");
        assert!(result.is_err());
    }

    #[test]
    fn test_decode_hex_invalid_char() {
        let result = decode_hex("zzzz");
        assert!(result.is_err());
    }

    #[test]
    fn decode_key_material_hex_matches_decode_hex() {
        let hex_str = "a1b2c3d4e5f6789012345678abcdef0123456789abcdef0123456789abcdef01";
        let material = decode_key_material(hex_str).unwrap();
        assert_eq!(&material[..], &decode_hex(hex_str).unwrap()[..]);
        assert_eq!(material.len(), 32);

        // Same accepted forms as decode_hex: `0x` prefix and surrounding whitespace.
        let prefixed = format!("  0x{hex_str}\n");
        assert_eq!(&decode_key_material(&prefixed).unwrap()[..], &material[..]);
    }

    /// Official BIP-39 English vectors: `(entropy hex, mnemonic)`. Source:
    /// https://github.com/trezor/python-mnemonic/blob/master/vectors.json
    /// (cited by https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki).
    /// The vectors' `seed` column is PBKDF2 with passphrase "TREZOR" and is
    /// deliberately NOT used: the key is the ENTROPY, never the seed.
    const BIP39_VECTORS: &[(&str, &str)] = &[
        (
            "0000000000000000000000000000000000000000000000000000000000000000",
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art",
        ),
        (
            "7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f",
            "legal winner thank year wave sausage worth useful legal winner thank year wave sausage worth useful legal winner thank year wave sausage worth title",
        ),
        (
            "8080808080808080808080808080808080808080808080808080808080808080",
            "letter advice cage absurd amount doctor acoustic avoid letter advice cage absurd amount doctor acoustic avoid letter advice cage absurd amount doctor acoustic bless",
        ),
        (
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo vote",
        ),
    ];

    #[test]
    fn decode_key_material_matches_official_bip39_vectors() {
        for (entropy_hex, mnemonic) in BIP39_VECTORS {
            let from_mnemonic = decode_key_material(mnemonic).unwrap();
            let from_hex = decode_key_material(entropy_hex).unwrap();
            assert_eq!(
                &from_mnemonic[..],
                &from_hex[..],
                "a mnemonic is the same key as its entropy hex"
            );
            assert_eq!(from_mnemonic.len(), 32);
            assert_eq!(&from_mnemonic[..], &decode_hex(entropy_hex).unwrap()[..]);
        }
    }

    #[test]
    fn bip39_vectors_roundtrip_entropy_to_mnemonic() {
        // The vectors are the official entropy↔mnemonic pairs: regenerating
        // the phrase from the entropy must give the exact vector text.
        for (entropy_hex, mnemonic) in BIP39_VECTORS {
            let entropy = decode_hex(entropy_hex).unwrap();
            let regenerated = Mnemonic::from_entropy(&entropy).unwrap();
            assert_eq!(&regenerated.to_string(), mnemonic);
        }
    }

    #[test]
    fn decode_key_material_rejects_non_24_word_phrases() {
        // 12/15/18/21 words decode to 16/20/24/28 bytes, which `Cipher::new`
        // would PBKDF2-stretch as a passphrase: rejected explicitly.
        for words in [12, 15, 18, 21] {
            let phrase = vec!["abandon"; words].join(" ");
            let err = decode_key_material(&phrase).unwrap_err();
            assert!(matches!(err, CryptoError::InvalidKey(_)), "got: {err}");
            assert!(
                err.to_string().contains("24 words"),
                "{words} words must be rejected for not being 24: {err}"
            );
            assert!(!err.to_string().contains("abandon"), "leaked: {err}");
        }
    }

    #[test]
    fn decode_key_material_rejects_a_bip39_passphrase() {
        // The passphrase is a second argument of BIP-39, not part of the
        // phrase: it is rejected explicitly (never silently ignored) and the
        // error never echoes the phrase nor the passphrase.
        let with_passphrase = format!("{} TREZOR", BIP39_VECTORS[0].1);
        let err = decode_key_material(&with_passphrase).unwrap_err();
        assert!(matches!(err, CryptoError::InvalidKey(_)), "got: {err}");
        assert!(
            err.to_string().contains("passphrase"),
            "the error must name the unsupported passphrase: {err}"
        );
        assert!(!err.to_string().contains("abandon"), "leaked: {err}");
        assert!(!err.to_string().contains("TREZOR"), "leaked: {err}");
    }

    #[test]
    fn decode_key_material_rejects_an_invalid_checksum() {
        let phrase = vec!["abandon"; 24].join(" ");
        let err = decode_key_material(&phrase).unwrap_err();
        assert!(matches!(err, CryptoError::InvalidKey(_)), "got: {err}");
        assert!(!err.to_string().contains("abandon"), "leaked: {err}");
    }

    #[test]
    fn decode_key_material_rejects_empty_input() {
        // An empty value must never reach `Cipher::new` as an empty passphrase
        // (the env source and an empty stdin line can both carry it). `0x` is
        // included: `decode_hex` strips the prefix and yields zero bytes.
        for empty in ["", "   ", "\n", "0x", "0X"] {
            let err = decode_key_material(empty).unwrap_err();
            assert!(matches!(err, CryptoError::InvalidKey(_)), "got: {err}");
        }
    }

    #[test]
    fn decode_key_material_rejects_garbage_without_echoing_it() {
        // The detailed hex diagnostic is dropped in favour of one stable
        // message naming both accepted forms; the input is never echoed.
        let err = decode_key_material("zzzz").unwrap_err();
        assert!(matches!(err, CryptoError::InvalidKey(_)), "got: {err}");
        assert!(
            err.to_string().contains("hex") && err.to_string().contains("BIP-39"),
            "the error names both accepted forms: {err}"
        );
        assert!(!err.to_string().contains("zzzz"), "leaked: {err}");
    }

    #[test]
    fn test_cipher_roundtrip() {
        let key = b"this is exactly 32 bytes in len!";
        assert_eq!(key.len(), 32);
        let cipher = Cipher::new(key);
        let plaintext = b"Hello, VantaDB encryption!";
        let encrypted = cipher.encrypt(plaintext);
        let decrypted = cipher.decrypt(&encrypted).unwrap();
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_cipher_short_key_derivation() {
        let short_key = b"short key";
        let cipher = Cipher::new(short_key);
        let data = b"some data";
        let encrypted = cipher.encrypt(data);
        let decrypted = cipher.decrypt(&encrypted).unwrap();
        assert_eq!(decrypted, data);
    }

    #[test]
    fn test_short_key_uses_kdf_framing() {
        // A derived (short) key must produce a PBKDF2-framed message: the
        // version byte plus a 16-byte random salt precede the nonce.
        let cipher = Cipher::new(b"short key");
        let encrypted = cipher.encrypt(b"data");
        assert_eq!(encrypted[0], KDF_FRAME_VERSION);
        assert!(encrypted.len() >= KDF_FRAME_MIN);
        // Salt must be fresh per message (two encryptions, different salt).
        let second = cipher.encrypt(b"data");
        assert_ne!(
            &encrypted[1..1 + KDF_SALT_LEN],
            &second[1..1 + KDF_SALT_LEN]
        );
        let decrypted = cipher.decrypt(&encrypted).unwrap();
        assert_eq!(decrypted, b"data");
    }

    #[test]
    fn test_legacy_sha256_message_still_decrypts() {
        // Backward compatibility (AUDREP-10): a message written by the old
        // format — key = SHA-256(passphrase), framing = [nonce][ct+tag] — must
        // still decrypt with the new PBKDF2 cipher.
        let password = b"short key";
        let legacy_key: [u8; 32] = Sha256::digest(password).into();
        let legacy_cipher = Aes256Gcm::new_from_slice(&legacy_key).unwrap();
        let mut legacy_nonce_bytes = [0u8; 12];
        rand::rng().fill_bytes(&mut legacy_nonce_bytes);
        let nonce = AesNonce::from(legacy_nonce_bytes);
        let ct = legacy_cipher
            .encrypt(&nonce, b"legacy payload".as_slice())
            .expect("legacy encryption is infallible");
        let mut legacy_message = Vec::with_capacity(12 + ct.len());
        legacy_message.extend_from_slice(nonce.as_slice());
        legacy_message.extend_from_slice(&ct);

        let new_cipher = Cipher::new(password);
        let decrypted = new_cipher.decrypt(&legacy_message).unwrap();
        assert_eq!(decrypted, b"legacy payload");
    }

    #[test]
    fn test_raw_key_message_still_decrypts_without_header() {
        // The 32-byte raw-key path keeps the original framing (no version/salt
        // header) — the same bytes old versions produced, so existing files
        // encrypted with a proper 32-byte key remain fully compatible.
        let raw = [0x42u8; 32];
        let cipher = Cipher::new(&raw);
        let encrypted = cipher.encrypt(b"raw payload");
        let decrypted = cipher.decrypt(&encrypted).unwrap();
        assert_eq!(decrypted, b"raw payload");
    }

    #[test]
    fn test_cipher_different_keys_fail() {
        let key_a = [0u8; 32];
        let key_b = [1u8; 32];
        let cipher_a = Cipher::new(&key_a);
        let cipher_b = Cipher::new(&key_b);
        let encrypted = cipher_a.encrypt(b"secret");
        assert!(cipher_b.decrypt(&encrypted).is_err());
    }

    #[test]
    fn test_cipher_empty_data() {
        let key = [0x42u8; 32];
        let cipher = Cipher::new(&key);
        let encrypted = cipher.encrypt(b"");
        let decrypted = cipher.decrypt(&encrypted).unwrap();
        assert!(decrypted.is_empty());
    }

    #[test]
    fn test_decrypt_truncated_data() {
        let key = [0u8; 32];
        let cipher = Cipher::new(&key);
        let result = cipher.decrypt(&[0u8; 20]);
        assert!(result.is_err());
    }

    #[test]
    fn test_encryption_stream_roundtrip() {
        let key = [0xABu8; 32];
        let cipher = Cipher::new(&key);
        let mut buf = Cursor::new(Vec::new());
        {
            let mut writer = EncryptionStream::new(&mut buf, cipher);
            writer.write_all(b"hello ").unwrap();
            writer.write_all(b"world").unwrap();
            writer.flush().unwrap();
        }
        let encrypted_bytes = buf.into_inner();
        // Now read back using a cursor over the encrypted bytes
        let cipher = Cipher::new(&[0xABu8; 32]);
        let read_cursor = Cursor::new(encrypted_bytes);
        let mut reader = EncryptionStream::new(read_cursor, cipher);
        let mut output = String::new();
        reader.read_to_string(&mut output).unwrap();
        assert_eq!(output, "hello world");
    }

    #[test]
    fn test_encryption_stream_wrong_key() {
        let key_a = [0xAAu8; 32];
        let key_b = [0xBBu8; 32];
        let cipher = Cipher::new(&key_a);
        let mut buf = Cursor::new(Vec::new());
        {
            let mut writer = EncryptionStream::new(&mut buf, cipher);
            writer.write_all(b"secret data").unwrap();
            writer.flush().unwrap();
        }
        let encrypted_bytes = buf.into_inner();
        let read_cursor = Cursor::new(encrypted_bytes);
        let cipher_b = Cipher::new(&key_b);
        let mut reader = EncryptionStream::new(read_cursor, cipher_b);
        let mut output = Vec::new();
        let result = reader.read_to_end(&mut output);
        assert!(result.is_err());
    }

    #[test]
    fn test_encryption_stream_partial_reads() {
        let key = [0xCDu8; 32];
        let cipher = Cipher::new(&key);
        let mut buf = Cursor::new(Vec::new());
        {
            let mut writer = EncryptionStream::new(&mut buf, cipher);
            writer
                .write_all(b"this is a longer message to test partial reads")
                .unwrap();
            writer.flush().unwrap();
        }
        let encrypted_bytes = buf.into_inner();
        let read_cursor = Cursor::new(encrypted_bytes);
        let cipher = Cipher::new(&[0xCDu8; 32]);
        let mut reader = EncryptionStream::new(read_cursor, cipher);
        let mut chunk = [0u8; 10];
        let mut result = Vec::new();
        loop {
            let n = reader.read(&mut chunk).unwrap();
            if n == 0 {
                break;
            }
            result.extend_from_slice(&chunk[..n]);
        }
        assert_eq!(result, b"this is a longer message to test partial reads");
    }

    #[test]
    fn test_encryption_stream_rejects_oversized_frame() {
        // AUDREP-31: a forged header with an absurd frame length must fail
        // before allocating, not OOM (previously up to u32::MAX / 4GiB).
        let forged_header = u32::MAX.to_le_bytes();

        let read_cursor = Cursor::new(forged_header);
        let cipher = Cipher::new(&[0xEEu8; 32]);
        let mut reader = EncryptionStream::new(read_cursor, cipher);
        let mut output = Vec::new();
        let err = reader.read_to_end(&mut output).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert!(output.is_empty());
    }

    #[serial_test::serial]
    #[test]
    fn test_from_env_not_set() {
        std::env::remove_var("VANTADB_ENCRYPTION_KEY");
        let result = Cipher::from_env();
        assert!(matches!(result, Err(CryptoError::KeyNotSet)));
    }

    #[test]
    fn test_derive_namespace_binds_namespace_and_version() {
        let master = Cipher::new(&[0x11u8; 32]);
        let a1 = master.derive_namespace("ns-a", 1).unwrap();
        let b1 = master.derive_namespace("ns-b", 1).unwrap();
        let a2 = master.derive_namespace("ns-a", 2).unwrap();
        let encrypted = a1.encrypt(b"secret");
        assert_eq!(a1.decrypt(&encrypted).unwrap(), b"secret");
        assert!(
            b1.decrypt(&encrypted).is_err(),
            "namespace participates in the key"
        );
        assert!(
            a2.decrypt(&encrypted).is_err(),
            "version participates in the key"
        );
    }

    #[test]
    fn test_derive_namespace_is_deterministic() {
        let master = Cipher::new(&[0x22u8; 32]);
        let first = master.derive_namespace("ns", 7).unwrap();
        let second = master.derive_namespace("ns", 7).unwrap();
        let encrypted = first.encrypt(b"x");
        assert_eq!(second.decrypt(&encrypted).unwrap(), b"x");
    }

    #[test]
    fn test_derive_namespace_rejects_passphrase_master() {
        let master = Cipher::new(b"short passphrase");
        let result = master.derive_namespace("ns", 1);
        assert!(matches!(result, Err(CryptoError::InvalidKey(_))));
    }

    #[test]
    fn test_decode_hex_multibyte_degrades_instead_of_panicking() {
        // F-01: a multibyte char at an even byte offset must be an error,
        // not a char-boundary panic (env-fed key path).
        let result = decode_hex("aa€x");
        assert!(matches!(result, Err(CryptoError::InvalidKey(_))));
    }

    #[test]
    fn test_encrypt_uses_fresh_nonce_per_message() {
        let cipher = Cipher::new(&[0x33u8; 32]);
        let first = cipher.encrypt(b"same plaintext");
        let second = cipher.encrypt(b"same plaintext");
        assert_ne!(
            &first[..12],
            &second[..12],
            "fresh random nonce per message (12-byte prefix)"
        );
        assert_eq!(cipher.decrypt(&first).unwrap(), b"same plaintext");
        assert_eq!(cipher.decrypt(&second).unwrap(), b"same plaintext");
    }

    // ── ADR-0057 W1: at-rest primitives ──────────────────────────────────

    /// Hex of a 32-byte key.
    fn hex_of(key: &[u8; 32]) -> String {
        key.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// A shell command that prints `text` without a trailing newline.
    fn echo_cmd(text: &str) -> String {
        if cfg!(windows) {
            format!("echo {text}")
        } else {
            format!("printf %s {text}")
        }
    }

    #[test]
    fn key_from_file_reads_hex_and_rejects_world_readable_on_unix() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("master.key");
        let hex = hex_of(
            &[0xa1, 0xb2, 0xc3, 0xd4, 0x11, 0x22, 0x33, 0x44]
                .repeat(4)
                .try_into()
                .unwrap(),
        );
        std::fs::write(&path, format!("{hex}\n")).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        }

        // A regular file holding the hex key resolves to the key bytes.
        let material = KeySource::File(path.clone()).read_key_material().unwrap();
        assert_eq!(material.len(), 32);
        assert_eq!(material[..4], [0xa1, 0xb2, 0xc3, 0xd4]);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            // Group/other access is refused (ADR-0057 D2).
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            let err = KeySource::File(path.clone())
                .read_key_material()
                .unwrap_err();
            assert!(matches!(err, CryptoError::KeySourceFailed(_)), "got: {err}");
            assert!(err.to_string().contains("group or other"), "got: {err}");

            // 0600 is accepted.
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
            assert!(KeySource::File(path.clone()).read_key_material().is_ok());

            // A symlink is refused.
            let link = dir.path().join("link.key");
            std::os::unix::fs::symlink(&path, &link).unwrap();
            let err = KeySource::File(link).read_key_material().unwrap_err();
            assert!(matches!(err, CryptoError::KeySourceFailed(_)), "got: {err}");
            assert!(err.to_string().contains("symlink"), "got: {err}");
        }
    }

    #[test]
    fn key_from_command_reads_stdout_and_never_logs_it() {
        let key = [0x5au8; 32];
        let hex = hex_of(&key);
        let material = KeySource::Command(echo_cmd(&hex))
            .read_key_material()
            .unwrap();
        assert_eq!(material.len(), 32);
        assert_eq!(material[..], key[..]);

        // Output that is not a hex key fails, and the error never carries the
        // printed material.
        let secret = "s3cr3t-not-hex";
        let err = KeySource::Command(echo_cmd(secret))
            .read_key_material()
            .unwrap_err();
        assert!(matches!(err, CryptoError::KeySourceFailed(_)), "got: {err}");
        assert!(
            !err.to_string().contains(secret),
            "the key material leaked into the error: {err}"
        );

        // A failing command reports only its exit status.
        let err = KeySource::Command("exit 3".to_string())
            .read_key_material()
            .unwrap_err();
        assert!(matches!(err, CryptoError::KeySourceFailed(_)), "got: {err}");
        assert!(err.to_string().contains("status"), "got: {err}");
    }

    #[test]
    fn key_sources_have_fixed_precedence_env_file_cmd() {
        let dir = tempfile::tempdir().unwrap();
        let env_key = [0x11u8; 32];
        let file_key = [0x22u8; 32];
        let cmd_key = [0x33u8; 32];

        let path = dir.path().join("master.key");
        std::fs::write(&path, hex_of(&file_key)).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        let cmd = echo_cmd(&hex_of(&cmd_key));

        // 1. The environment wins.
        let cipher = resolve_master_key(Some(&hex_of(&env_key)), Some(&path), Some(&cmd)).unwrap();
        assert_eq!(*cipher.raw_key_bytes().unwrap(), env_key);

        // 2. Without the environment, the file wins.
        let cipher = resolve_master_key(None, Some(&path), Some(&cmd)).unwrap();
        assert_eq!(*cipher.raw_key_bytes().unwrap(), file_key);

        // 3. Without environment and file, the command wins.
        let cipher = resolve_master_key(None, None, Some(&cmd)).unwrap();
        assert_eq!(*cipher.raw_key_bytes().unwrap(), cmd_key);

        // 4. With no source at all there is no key.
        let err = resolve_master_key(None, None, None).unwrap_err();
        assert!(matches!(err, CryptoError::KeyNotSet), "got: {err}");
    }

    #[test]
    fn cipher_encrypt_decrypt_legacy_behaviour_is_unchanged() {
        // Raw 32-byte key: [nonce(12)][ct+tag] — unchanged since v0.4.
        let cipher = Cipher::new(&[0x42u8; 32]);
        let plaintext = b"legacy framing";
        let encrypted = cipher.encrypt(plaintext);
        assert_eq!(encrypted.len(), 12 + plaintext.len() + 16);
        assert_eq!(cipher.decrypt(&encrypted).unwrap(), plaintext);

        // Two encryptions of the same plaintext use different nonces.
        let other = cipher.encrypt(plaintext);
        assert_ne!(&encrypted[..12], &other[..12]);

        // Short key: the PBKDF2 frame is still [version][salt(16)][nonce][ct+tag].
        let short = Cipher::new(b"short key");
        let framed = short.encrypt(plaintext);
        assert_eq!(framed[0], KDF_FRAME_VERSION);
        assert!(framed.len() >= KDF_FRAME_MIN);
        assert_eq!(short.decrypt(&framed).unwrap(), plaintext);
    }

    #[test]
    fn derive_kek_uses_the_caller_supplied_salt() {
        let master = Cipher::new(&[0x55u8; 32]);
        let salt_a = [0xABu8; 32];
        let salt_b = [0xCDu8; 32];

        let kek_a = master.derive_kek(&salt_a, 1).unwrap();
        let kek_a_again = master.derive_kek(&salt_a, 1).unwrap();
        let kek_b = master.derive_kek(&salt_b, 1).unwrap();
        let kek_v2 = master.derive_kek(&salt_a, 2).unwrap();

        // Deterministic for the same salt and version.
        let sealed = kek_a
            .encrypt_with_nonce(&[7u8; 12], b"payload", b"aad")
            .unwrap();
        assert_eq!(
            kek_a_again
                .decrypt_with_nonce(&[7u8; 12], &sealed, b"aad")
                .unwrap(),
            b"payload"
        );

        // A different salt (or version) yields a different key: the sealed
        // payload does not authenticate.
        assert!(kek_b
            .decrypt_with_nonce(&[7u8; 12], &sealed, b"aad")
            .is_err());
        assert!(kek_v2
            .decrypt_with_nonce(&[7u8; 12], &sealed, b"aad")
            .is_err());

        // The KEK is not the namespace-envelope key either.
        let ns = master.derive_namespace("ns", 1).unwrap();
        assert!(ns.decrypt_with_nonce(&[7u8; 12], &sealed, b"aad").is_err());
    }

    /// FIND-591: the AEAD envelope VFile seals/opens (`seal_node`/
    /// `open_node` → `Cipher::{encrypt,decrypt}_with_nonce`) runs under
    /// Miri — `cpufeatures` disables CPU-feature detection under
    /// `cfg(miri)`, so `aes`/`polyval` exercise their software backend.
    /// The `miri_` prefix makes the CI `-- miri` filter pick this up.
    #[test]
    fn miri_aead_envelope_roundtrip() {
        let cipher = Cipher::new(&[0x5Au8; 32]);
        let nonce = [3u8; 12];
        // The AAD is an opaque blob for the cipher: `vfile_crypto::seal_node`
        // binds artifact ‖ version ‖ epoch ‖ slot ‖ length ‖ segment identity
        // (see `AadBuilder`). Two distinct blobs stand in for "same slot,
        // same segment" vs "another slot or segment".
        let aad = b"vantafile-v4-slot-64-vstore_L0";
        let plaintext = b"node-header-and-vector-payload";

        let sealed = cipher
            .encrypt_with_nonce(&nonce, plaintext, aad)
            .expect("seal");
        assert_eq!(
            cipher
                .decrypt_with_nonce(&nonce, &sealed, aad)
                .expect("open"),
            plaintext
        );
        // AAD binds the envelope to its slot: a different slot rejects.
        assert!(cipher
            .decrypt_with_nonce(&nonce, &sealed, b"vantafile-v4-slot-128-vstore_L0")
            .is_err());
        // A wrong nonce rejects as well.
        assert!(cipher.decrypt_with_nonce(&[9u8; 12], &sealed, aad).is_err());
    }

    #[test]
    fn raw_key_bytes_rejects_a_passphrase_cipher() {
        let raw = [0x77u8; 32];
        assert_eq!(*Cipher::new(&raw).raw_key_bytes().unwrap(), raw);

        let err = Cipher::new(b"a passphrase").raw_key_bytes().unwrap_err();
        assert!(matches!(err, CryptoError::InvalidKey(_)), "got: {err}");

        // The same rule applies to the KEK derivation.
        let err = Cipher::new(b"a passphrase")
            .derive_kek(&[0u8; 32], 1)
            .unwrap_err();
        assert!(matches!(err, CryptoError::InvalidKey(_)), "got: {err}");
    }

    #[test]
    fn zeroize_wipes_transient_key_material() {
        // FIND-195 (mitad 2): transient key copies must be wiped, and the
        // raw-key accessor returns a holder that wipes itself on drop.
        let mut key = [0xA5u8; 32];
        key.zeroize();
        assert_eq!(key, [0u8; 32]);

        let mut buf = b"transient-key-material".to_vec();
        buf.zeroize();
        assert!(buf.iter().all(|&b| b == 0), "Vec<u8> zeroize must wipe");

        let holder = Zeroizing::new([0x11u8; 32]);
        assert_eq!(format!("{holder:?}"), "Zeroizing(<redacted>)");

        let cipher = Cipher::new(&[0x42u8; 32]);
        let raw: Zeroizing<[u8; 32]> = cipher.raw_key_bytes().expect("raw key");
        assert_eq!(*raw, [0x42u8; 32]);

        // Derived ciphers still work after the transient copy is zeroized.
        let derived = cipher.derive_namespace("ns", 0).expect("derive namespace");
        let sealed = derived.encrypt(b"payload");
        assert_eq!(derived.decrypt(&sealed).expect("decrypt"), b"payload");
    }

    #[test]
    fn error_variants_map_to_stable_codes() {
        use crate::error::Error;

        // The four encryption variants reuse the canonical code set: the wire
        // contract (10 codes, docs/api/ERROR_HANDLING.md §1.1) does not grow,
        // so no binding has to learn a new code.
        assert_eq!(
            Error::EncryptionKeyRequired {
                artifact: "wal".into()
            }
            .code(),
            "VANTADB_VALIDATION_ERROR"
        );
        assert_eq!(
            Error::EncryptionKeyRejected {
                artifact: "wal".into()
            }
            .code(),
            "VANTADB_VALIDATION_ERROR"
        );
        assert_eq!(
            Error::EncryptionCorrupt {
                artifact: "wal".into(),
                detail: "crc".into()
            }
            .code(),
            "VANTADB_CORRUPT"
        );
        assert_eq!(
            Error::EncryptionUnsupported {
                artifact: "wal".into(),
                found_version: 9
            }
            .code(),
            "VANTADB_VALIDATION_ERROR"
        );

        // "Wrong key" and "tampered" are indistinguishable — the message says so.
        let rejected = Error::EncryptionKeyRejected {
            artifact: "wal".into(),
        };
        assert!(
            rejected.to_string().contains("wrong key or tampered"),
            "got: {rejected}"
        );

        // Every code stays inside the canonical `VANTADB_*` family.
        for code in [
            rejected.code(),
            Error::EncryptionKeyRequired {
                artifact: "wal".into(),
            }
            .code(),
            Error::EncryptionCorrupt {
                artifact: "wal".into(),
                detail: String::new(),
            }
            .code(),
            Error::EncryptionUnsupported {
                artifact: "wal".into(),
                found_version: 9,
            }
            .code(),
        ] {
            assert!(code.starts_with("VANTADB_"), "got: {code}");
        }
    }

    #[test]
    fn plaintext_path_is_byte_identical_without_key() {
        // The feature compiled but **no key configured**: the storage path
        // stays plaintext — the payload is written verbatim, with no envelope
        // and no extra bytes. The feature is inert without a key.
        use crate::config::Config;
        use crate::sdk::{Embedded, MemoryInput};

        let dir = tempfile::tempdir().unwrap();
        let canary = "VANTADB-PLAINTEXT-CANARY-8f3a1c";
        let engine = Embedded::open_with_config(
            Config::default().with_storage_path(dir.path().to_string_lossy().to_string()),
        )
        .unwrap();
        engine.put(MemoryInput::new("ns", "key", canary)).unwrap();
        engine.close().unwrap();

        let mut files = Vec::new();
        collect_files(dir.path(), &mut files);
        assert!(!files.is_empty(), "the engine wrote no artefact at all");
        let found = files.iter().any(|path| {
            let bytes = std::fs::read(path).unwrap_or_default();
            bytes.windows(canary.len()).any(|w| w == canary.as_bytes())
        });
        assert!(
            found,
            "without a key the payload must be stored in the clear (no envelope)"
        );
    }

    #[test]
    fn encryption_context_refcounts_concurrent_handles_per_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        let mut g1 = EncryptionContext::acquire(root);
        let g2 = EncryptionContext::acquire(root);
        g1.set_material(Some(std::sync::Arc::new(Zeroizing::new(vec![0x11; 32]))));
        g1.register(true, true);

        // Dropping the first handle keeps entries alive for the second handle.
        drop(g1);
        assert!(encryption_decision_for(root).is_some());
        assert_eq!(encrypted_detected_for(root), Some(true));

        // Dropping the last handle purges both tables.
        drop(g2);
        assert!(encryption_decision_for(root).is_none());
        assert!(encrypted_detected_for(root).is_none());
    }

    /// The bounded purge is by generation: a context whose generation was
    /// superseded never evicts the newer registration (FIND-1107).
    ///
    /// White-box on purpose: the superseding registration is installed through
    /// the private state. From the public API every handle joins the live
    /// generation, so today the generation guard is defence-in-depth on top of
    /// the refcount and the single lock; this test pins the purge rule itself.
    /// nextest runs one process per test, so the global tables cannot
    /// contaminate another test.
    #[test]
    fn a_stale_context_never_evicts_a_newer_registration() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        let mut stale = EncryptionContext::acquire(root);
        let peer = EncryptionContext::acquire(root);
        stale.set_material(Some(std::sync::Arc::new(Zeroizing::new(vec![0x11; 32]))));
        stale.register(true, true);

        // A newer registration superseded the one above: the tables are
        // process-wide, and a fresh registration owns its own generation.
        let newer_generation = {
            let mut state = process_crypto().lock();
            let generation = state.next_generation();
            state.register_key(
                root,
                Some(std::sync::Arc::new(Zeroizing::new(vec![0x22; 32]))),
                Some(generation),
            );
            state.register_detected(root, false, Some(generation));
            generation
        };

        // The stale handles drop last: the entries belong to
        // `newer_generation` and must survive.
        drop(stale);
        drop(peer);
        assert!(
            encryption_decision_for(root).is_some(),
            "a stale context must not evict a newer key registration"
        );
        assert_eq!(
            encrypted_detected_for(root),
            Some(false),
            "a stale context must not evict a newer detection record"
        );

        // The generation that owns the entries purges them.
        process_crypto()
            .lock()
            .purge_generation(root, newer_generation);
        assert!(encryption_decision_for(root).is_none());
        assert!(encrypted_detected_for(root).is_none());
    }

    #[test]
    fn a_plaintext_context_keeps_its_material_but_registers_no_key() {
        // ADR-0057 D7: a plaintext database with a key configured records
        // "plaintext" in the table while the context still holds the material
        // (the engine warns about the ignored key).
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        let mut context = EncryptionContext::acquire(root);
        context.set_material(Some(std::sync::Arc::new(Zeroizing::new(vec![0x33; 32]))));
        context.register(false, false);

        assert!(matches!(encryption_decision_for(root), Some(None)));
        assert!(
            context.material().is_some(),
            "the resolved key stays readable on the context"
        );
        assert_eq!(encrypted_detected_for(root), Some(false));

        drop(context);
        assert!(encryption_decision_for(root).is_none());
        assert!(encrypted_detected_for(root).is_none());
    }

    #[test]
    fn refresh_reconfirms_the_key_without_rewriting_the_detection_record() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        let mut context = EncryptionContext::acquire(root);
        context.set_material(Some(std::sync::Arc::new(Zeroizing::new(vec![0x44; 32]))));
        // A brand-new database: encrypt, with no ciphertext detected on disk.
        context.register(true, false);
        assert_eq!(encrypted_detected_for(root), Some(false));

        context.refresh();
        assert_eq!(
            encrypted_detected_for(root),
            Some(false),
            "refresh must not turn a brand-new verdict into a detected one"
        );
        assert!(encryption_decision_for(root).is_some());

        drop(context);
        assert!(encryption_decision_for(root).is_none());
        assert!(encrypted_detected_for(root).is_none());
    }

    /// Collect every file under `dir` (recursively).
    fn collect_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_files(&path, out);
            } else {
                out.push(path);
            }
        }
    }
}
