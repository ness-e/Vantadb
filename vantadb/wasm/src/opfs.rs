use js_sys::{Function, Promise, Reflect, Uint8Array};
use std::sync::OnceLock;
use wasm_bindgen::prelude::*;

/// Storage quota information returned by `navigator.storage.estimate()`.
#[derive(Debug, Clone)]
pub struct QuotaInfo {
    /// Current usage in bytes.
    pub usage: u64,
    /// Quota limit in bytes (may be `None` if unlimited/unavailable).
    pub quota: Option<u64>,
    /// Usage as a percentage of quota (0.0-1.0), `None` if quota unknown.
    pub usage_ratio: Option<f64>,
}

impl QuotaInfo {
    /// Returns `true` if usage is at or above 90% of quota.
    pub fn is_near_limit(&self) -> bool {
        self.usage_ratio.is_some_and(|r| r >= 0.9)
    }

    /// Returns a human-readable description.
    pub fn describe(&self) -> String {
        match self.quota {
            Some(q) => format!(
                "Storage: {} / {} bytes ({:.1}%)",
                self.usage,
                q,
                self.usage_ratio.unwrap_or(0.0) * 100.0
            ),
            None => format!("Storage: {} bytes (quota unknown)", self.usage),
        }
    }
}

/// Error type for quota-exceeded conditions with actionable details.
#[derive(Debug)]
pub struct QuotaExceededError {
    /// Human-readable error message describing the failed write or append.
    pub message: String,
    /// Optional storage quota snapshot captured when the error occurred.
    pub quota_info: Option<QuotaInfo>,
}

impl QuotaExceededError {
    fn new(message: String, quota_info: Option<QuotaInfo>) -> Self {
        Self {
            message,
            quota_info,
        }
    }

    /// Convert to a `JsValue` suitable for returning from WASM.
    pub fn to_js_value(&self) -> JsValue {
        let obj = js_sys::Object::new();
        Reflect::set(&obj, &"name".into(), &"QuotaExceededError".into()).ok();
        Reflect::set(&obj, &"message".into(), &self.message.clone().into()).ok();
        if let Some(q) = &self.quota_info {
            let qi = js_sys::Object::new();
            Reflect::set(&qi, &"usage".into(), &(q.usage as f64).into()).ok();
            if let Some(quota) = q.quota {
                Reflect::set(&qi, &"quota".into(), &(quota as f64).into()).ok();
            }
            if let Some(ratio) = q.usage_ratio {
                Reflect::set(&qi, &"usageRatio".into(), &ratio.into()).ok();
            }
            Reflect::set(&qi, &"description".into(), &q.describe().into()).ok();
            Reflect::set(&obj, &"quotaInfo".into(), &qi).ok();
        }
        obj.into()
    }
}

/// Check if a `JsValue` represents a `QuotaExceededError` DOMException.
fn is_quota_exceeded_error(e: &JsValue) -> bool {
    Reflect::get(e, &"name".into())
        .ok()
        .and_then(|v| v.as_string())
        .as_deref()
        == Some("QuotaExceededError")
}

/// Emit `console.warn(msg)` when a console exists (best-effort, never throws).
fn console_warn(msg: &str) {
    let global = js_sys::global();
    let console = js_sys::Reflect::get(&global, &"console".into()).ok();
    let warn = console
        .as_ref()
        .and_then(|c| js_sys::Reflect::get(c, &"warn".into()).ok());
    if let Some(w) = warn.and_then(|w| w.dyn_into::<js_sys::Function>().ok()) {
        let _ = w.call1(&JsValue::undefined(), &JsValue::from_str(msg));
    }
}

/// Outcome of querying or requesting persistent storage via
/// `navigator.storage.persisted()` / `navigator.storage.persist()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoragePersistStatus {
    /// Browser granted persistent storage (eviction-resistant).
    Granted,
    /// Browser denied persistence (e.g. incognito, quota policy) or storage
    /// is currently best-effort.
    Denied,
    /// `navigator.storage` or the requested method is unavailable in this
    /// environment (e.g. Node.js, older Safari, insecure context).
    Unsupported,
}

impl StoragePersistStatus {
    /// Canonical lowercase wire representation (`"granted"`, `"denied"`, or
    /// `"unsupported"`).
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Granted => "granted",
            Self::Denied => "denied",
            Self::Unsupported => "unsupported",
        }
    }

    /// Returns `true` when persistent storage is granted.
    pub fn is_granted(&self) -> bool {
        matches!(self, Self::Granted)
    }
}

/// Return `navigator.storage` when present and non-null/non-undefined.
fn storage_manager() -> Option<JsValue> {
    let global = js_sys::global();
    let navigator = Reflect::get(&global, &"navigator".into()).ok()?;
    if navigator.is_null() || navigator.is_undefined() {
        return None;
    }
    let storage = Reflect::get(&navigator, &"storage".into()).ok()?;
    if storage.is_null() || storage.is_undefined() {
        return None;
    }
    Some(storage)
}

/// Call a zero-argument boolean StorageManager method (`persist`/`persisted`).
/// Returns `Ok(StoragePersistStatus::Unsupported)` without panicking when
/// `navigator.storage` or the method is unavailable.
async fn call_storage_bool(method: &str) -> Result<StoragePersistStatus, JsValue> {
    let Some(storage) = storage_manager() else {
        return Ok(StoragePersistStatus::Unsupported);
    };
    let func = match Reflect::get(&storage, &method.into())
        .ok()
        .and_then(|v| v.dyn_into::<Function>().ok())
    {
        Some(f) => f,
        None => return Ok(StoragePersistStatus::Unsupported),
    };
    let promise = func
        .apply(&storage, &js_sys::Array::new())?
        .dyn_into::<Promise>()
        .map_err(|_| JsValue::from_str(&format!("expected Promise from storage.{method}()")))?;
    let val = wasm_bindgen_futures::JsFuture::from(promise).await?;
    match val.as_bool() {
        Some(true) => Ok(StoragePersistStatus::Granted),
        Some(false) => Ok(StoragePersistStatus::Denied),
        None => Err(JsValue::from_str(&format!(
            "expected boolean result from storage.{method}()"
        ))),
    }
}

// Single source of truth for OPFS file primitives: reuse `opfs_bridge.js`
// instead of duplicating getFileHandle/read/write/append via js_sys::Reflect.
#[wasm_bindgen(module = "/src/opfs_bridge.js")]
extern "C" {
    #[wasm_bindgen(js_name = openFile, catch)]
    fn bridge_open_file(dir_handle: &JsValue, path: &str, create: bool)
        -> Result<Promise, JsValue>;
    #[wasm_bindgen(js_name = readFile, catch)]
    fn bridge_read_file(handle: &JsValue) -> Result<Promise, JsValue>;
    #[wasm_bindgen(js_name = writeFile, catch)]
    fn bridge_write_file(handle: &JsValue, data: &Uint8Array) -> Result<Promise, JsValue>;
    #[wasm_bindgen(js_name = appendFile, catch)]
    fn bridge_append_file(handle: &JsValue, data: &Uint8Array) -> Result<Promise, JsValue>;
}

/// Copy bytes into a JS `Uint8Array` so async bridge calls never hold a view
/// into WASM linear memory across an `await` point (safe under `memory.grow`).
fn to_uint8_array(data: &[u8]) -> Uint8Array {
    let buf = Uint8Array::new_with_length(data.len() as u32);
    buf.copy_from(data);
    buf
}

/// A handle to an open OPFS file, wrapping a JS `FileSystemFileHandle`.
///
/// Provides read, write, append, and delete operations on a single file
/// within the Origin Private File System.
pub struct OpfsFile {
    handle: JsValue,
}

impl OpfsFile {
    /// Open or create a file at `path` inside the given directory handle.
    /// Returns `None` if the file does not exist and `create` is `false`.
    pub async fn open(
        dir_handle: &JsValue,
        path: &str,
        create: bool,
    ) -> Result<Option<Self>, JsValue> {
        let promise = bridge_open_file(dir_handle, path, create)?;
        let handle = wasm_bindgen_futures::JsFuture::from(promise).await?;
        if handle.is_null() || handle.is_undefined() {
            return Ok(None);
        }
        Ok(Some(Self { handle }))
    }

    /// Read the entire file contents as a `Vec<u8>`.
    pub async fn read(&self) -> Result<Vec<u8>, JsValue> {
        let promise = bridge_read_file(&self.handle)?;
        let value = wasm_bindgen_futures::JsFuture::from(promise).await?;
        let uint8 = Uint8Array::new(&value);
        let mut vec = vec![0u8; uint8.length() as usize];
        uint8.copy_to(&mut vec);
        Ok(vec)
    }

    /// Write data to the file, replacing its current contents.
    pub async fn write(&self, data: &[u8]) -> Result<(), JsValue> {
        let buf = to_uint8_array(data);
        let promise = bridge_write_file(&self.handle, &buf)?;
        wasm_bindgen_futures::JsFuture::from(promise).await?;
        Ok(())
    }

    /// Append data to the end of the file via `opfs_bridge.js::appendFile`.
    pub async fn append(&self, data: &[u8]) -> Result<(), JsValue> {
        let buf = to_uint8_array(data);
        let promise = bridge_append_file(&self.handle, &buf)?;
        wasm_bindgen_futures::JsFuture::from(promise).await?;
        Ok(())
    }

    /// Delete the file from OPFS. Returns `Ok(true)` if deleted.
    pub async fn delete(&self) -> Result<bool, JsValue> {
        js_call(&self.handle, "remove", &js_sys::Array::new()).await?;
        Ok(true)
    }

    /// Atomically rename this file within its OPFS directory.
    /// The handle remains valid and points to the new name.
    pub async fn move_to(&self, new_name: &str) -> Result<(), JsValue> {
        let args = js_sys::Array::new();
        args.push(&new_name.into());
        js_call(&self.handle, "move", &args).await?;
        Ok(())
    }
}

fn get_fn(obj: &JsValue, method: &str) -> Result<Function, JsValue> {
    let val = Reflect::get(obj, &method.into())?;
    val.dyn_into::<Function>()
}

async fn js_call(obj: &JsValue, method: &str, args: &js_sys::Array) -> Result<JsValue, JsValue> {
    let func = get_fn(obj, method)?;
    let result = func.apply(obj, args)?;
    let promise = result
        .dyn_into::<Promise>()
        .map_err(|_| JsValue::from_str("expected Promise from OPFS API"))?;
    wasm_bindgen_futures::JsFuture::from(promise).await
}

/// CRC-32 checksum table, computed once and cached.
fn crc32_table() -> &'static [u32; 256] {
    static TABLE: OnceLock<[u32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = [0u32; 256];
        for i in 0..256u32 {
            let mut crc = i;
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    crc >> 1 ^ 0xEDB88320
                } else {
                    crc >> 1
                };
            }
            table[i as usize] = crc;
        }
        table
    })
}

/// Compute CRC-32 checksum over `data` using the standard IEEE polynomial.
fn crc32(data: &[u8]) -> u32 {
    let table = crc32_table();
    let mut crc = !0u32;
    for &byte in data {
        crc = table[((crc as u8) ^ byte) as usize] ^ (crc >> 8);
    }
    !crc
}

// ── WSM-15: cross-context write locking (Web Locks API) ────────────────

/// Web Locks bridge for cross-context OPFS write exclusion (WSM-15).
///
/// Mirrors the IndexedDB bridge lock (`idb.rs`, `runWriteTx`) but scoped
/// per file: concurrent tabs/workers writing the SAME file serialize, while
/// writes to different files do not contend.
///
/// `vantaOpfsAcquireLock(name)` resolves with a `release` function once the
/// lock is granted — the lock stays held until `release()` is called (the
/// callback returns a promise settled by the caller; MDN "Advanced use").
/// Resolves with `null` when the Web Locks API is unavailable: the Rust
/// caller degrades fail-loud instead of writing without exclusion.
#[wasm_bindgen(inline_js = r#"
export function vantaOpfsAcquireLock(name) {
    if (typeof navigator === "undefined" || !navigator.locks ||
        typeof navigator.locks.request !== "function") {
        return Promise.resolve(null);
    }
    let release;
    const held = new Promise((resolve) => { release = resolve; });
    return new Promise((resolve, reject) => {
        try {
            navigator.locks.request(name, () => {
                resolve(release);
                return held;
            }).catch(reject);
        } catch (err) {
            reject(err);
        }
    });
}
"#)]
extern "C" {
    /// Acquire the Web Lock `name`; resolves to a release function, or `null`
    /// when the Web Locks API is unavailable.
    fn vantaOpfsAcquireLock(name: &str) -> Promise;
}

/// RAII guard that releases the Web Lock when dropped (error paths included).
///
/// Dropping the captured JS function does NOT call it — `Drop` must invoke
/// `release` explicitly, or the lock stays held until the context unloads.
struct WebLockGuard(Option<js_sys::Function>);

impl Drop for WebLockGuard {
    fn drop(&mut self) {
        if let Some(release) = self.0.take() {
            let _ = release.call0(&JsValue::undefined());
        }
    }
}

/// Acquire the cross-context Web Lock `name` (WSM-15).
///
/// Returns `Ok(Some(release))` once granted; `Ok(None)` when the Web Locks
/// API is unavailable in this environment.
async fn acquire_web_lock(name: &str) -> Result<Option<js_sys::Function>, JsValue> {
    let promise = vantaOpfsAcquireLock(name);
    let granted = wasm_bindgen_futures::JsFuture::from(promise).await?;
    if granted.is_null() || granted.is_undefined() {
        return Ok(None);
    }
    granted
        .dyn_into::<js_sys::Function>()
        .map(Some)
        .map_err(|_| JsValue::from_str("expected release function from vantaOpfsAcquireLock"))
}

/// OPFS-based persistent storage for VantaDB in browser environments.
///
/// Provides a simple KV-store interface over files in a dedicated OPFS directory.
/// Each file is a key; file contents are the values.
///
/// Mutating operations (`write_file`, `append_file`, `delete_file`) serialize
/// across tabs and workers through a per-file Web Lock (WSM-15). Reads are
/// lock-free: `write_file` publishes atomically (temp file + rename), so a
/// concurrent reader always observes a complete old or new file.
pub struct OpfsStorage {
    dir_handle: JsValue,
    /// Storage directory name — part of the per-file lock name so instances
    /// of different directories do not contend (WSM-15).
    name: String,
}

impl OpfsStorage {
    /// Open or create an OPFS storage directory with the given name.
    pub async fn open(name: &str) -> Result<Self, JsValue> {
        let global = js_sys::global();
        let navigator = Reflect::get(&global, &"navigator".into())?;
        let storage = Reflect::get(&navigator, &"storage".into())?;
        let root = js_call(&storage, "getDirectory", &js_sys::Array::new()).await?;
        let opts = js_sys::Object::new();
        Reflect::set(&opts, &"create".into(), &true.into())?;
        let args = js_sys::Array::new();
        args.push(&name.into());
        args.push(&opts);
        let dir_handle = js_call(&root, "getDirectoryHandle", &args).await?;
        Ok(Self {
            dir_handle,
            name: name.to_string(),
        })
    }

    /// Per-file cross-context lock name (WSM-15).
    ///
    /// Origin-scoped rendezvous: every VantaDB instance (tab or worker)
    /// writing the same directory + path must use this exact format so their
    /// writes serialize through the Web Locks API.
    fn write_lock_name(&self, path: &str) -> String {
        format!("vantadb-opfs-write:{}:{}", self.name, path)
    }

    /// Run `op` while holding the per-file cross-context write lock (WSM-15).
    ///
    /// Degrades **fail-loud** when the Web Locks API is unavailable: without
    /// it concurrent tabs/workers cannot be excluded, and interleaved OPFS
    /// writes lose data (shared temp file + append read-modify-write). Reads
    /// do not use this helper — `write_file` publishes atomically.
    async fn with_write_lock<T>(
        &self,
        path: &str,
        op: impl std::future::Future<Output = Result<T, JsValue>>,
    ) -> Result<T, JsValue> {
        let guard = match acquire_web_lock(&self.write_lock_name(path)).await? {
            Some(release) => WebLockGuard(Some(release)),
            None => {
                return Err(JsValue::from_str(&format!(
                    "Web Locks API unavailable — refusing OPFS write to '{path}' because \
                     cross-tab exclusion cannot be guaranteed (multi-tab corruption risk). \
                     Use Client.connect_idb for IndexedDB persistence, or a browser with \
                     Web Locks support (Chrome 69+, Firefox 96+, Safari 15.4+)."
                )));
            }
        };
        let result = op.await;
        drop(guard);
        result
    }

    /// Write data to a file at the given path in OPFS.
    ///
    /// Serializes with other writers of the same file via the per-file Web
    /// Lock (WSM-15); fails loud when Web Locks is unavailable. Uses an
    /// atomic write strategy: writes to a temp file first, then renames to
    /// the final path. Appends a CRC-32 footer to detect corruption on read.
    ///
    /// Performs a quota check before writing; returns a `QuotaExceededError`
    /// with actionable details if the write would likely exceed the storage quota.
    pub async fn write_file(&self, path: &str, data: &[u8]) -> Result<(), JsValue> {
        self.with_write_lock(path, self.write_file_unlocked(path, data))
            .await
    }

    /// `write_file` body — runs while the caller holds the per-file write lock.
    async fn write_file_unlocked(&self, path: &str, data: &[u8]) -> Result<(), JsValue> {
        // Pre-flight quota check (best-effort, non-blocking if estimate unavailable).
        let _ = self.check_quota_before_write(data.len() as u64).await;

        // Append CRC-32 footer so read_file can detect corruption.
        let checksum = crc32(data);
        let mut buf = Vec::with_capacity(data.len() + 4);
        buf.extend_from_slice(data);
        buf.extend_from_slice(&checksum.to_le_bytes());

        // Write to a temp file, then atomically rename to the final path.
        let tmp_path = format!("{}.tmp", path);
        let file = OpfsFile::open(&self.dir_handle, &tmp_path, true)
            .await?
            .ok_or_else(|| JsValue::from_str("OpfsFile::open returned None with create=true"))?;

        // Catch QuotaExceededError from the write and enrich with quota info.
        match file.write(&buf).await {
            Ok(()) => file.move_to(path).await,
            Err(e) if is_quota_exceeded_error(&e) => {
                let quota_info = self.estimate_quota().await.ok();
                Err(QuotaExceededError::new(
                    format!(
                        "QuotaExceededError writing '{}': {}",
                        path,
                        js_sys::Error::from(e)
                            .message()
                            .as_string()
                            .unwrap_or_default()
                    ),
                    quota_info,
                )
                .to_js_value())
            }
            Err(e) => Err(e),
        }
    }

    /// Read a file from OPFS, returning None if it does not exist.
    ///
    /// Verifies the CRC-32 footer appended by `write_file`. A footer
    /// mismatch (or a file too short to carry one) means the stored bytes
    /// are corrupt or were written by a foreign tool — this errors with a
    /// descriptive message instead of returning raw bytes that would later
    /// explode in JSON parsing far away from the actual cause.
    pub async fn read_file(&self, path: &str) -> Result<Option<Vec<u8>>, JsValue> {
        let file = match OpfsFile::open(&self.dir_handle, path, false).await? {
            Some(f) => f,
            None => return Ok(None),
        };
        let data = file.read().await?;
        // Verify the CRC-32 footer: the last 4 bytes must checksum the rest.
        // Anything shorter cannot have been written by `write_file`.
        if data.len() < 4 {
            return Err(JsValue::from_str(&format!(
                "storage corrupted: '{path}' is {} bytes, too short for a CRC-footer file",
                data.len()
            )));
        }
        let split = data.len() - 4;
        let stored = u32::from_le_bytes([
            data[split],
            data[split + 1],
            data[split + 2],
            data[split + 3],
        ]);
        let actual = crc32(&data[..split]);
        if stored != actual {
            return Err(JsValue::from_str(&format!(
                "storage corrupted: CRC-32 mismatch reading '{path}' \
                 (stored {stored:#010x}, computed {actual:#010x})"
            )));
        }
        Ok(Some(data[..split].to_vec()))
    }

    /// Delete a file at the given path from OPFS.
    ///
    /// Serializes with other writers of the same file via the per-file Web
    /// Lock (WSM-15); fails loud when Web Locks is unavailable.
    pub async fn delete_file(&self, path: &str) -> Result<(), JsValue> {
        self.with_write_lock(path, self.delete_file_unlocked(path))
            .await
    }

    async fn delete_file_unlocked(&self, path: &str) -> Result<(), JsValue> {
        let remove = get_fn(&self.dir_handle, "removeEntry")?;
        let val = remove.call1(&self.dir_handle, &path.into())?;
        let promise = val
            .dyn_into::<Promise>()
            .map_err(|_| JsValue::from_str("expected Promise from removeEntry"))?;
        match wasm_bindgen_futures::JsFuture::from(promise).await {
            Ok(_) => Ok(()),
            Err(e) => {
                let name = Reflect::get(&e, &"name".into())
                    .ok()
                    .and_then(|v| v.as_string());
                if name.as_deref() == Some("NotFoundError") {
                    return Ok(());
                }
                Err(e)
            }
        }
    }

    /// Append data to an existing file, keeping the CRC-footer format used
    /// by [`OpfsStorage::write_file`] so the result stays readable through
    /// `read_file`. Creates the file if it doesn't exist.
    ///
    /// Serializes with other writers of the same file via the per-file Web
    /// Lock (WSM-15), so the read-modify-write below is not interleaved by
    /// other tabs/workers. Performs a quota check before appending; returns
    /// a `QuotaExceededError` with actionable details if the append would
    /// likely exceed the storage quota.
    ///
    /// ponytail: full rewrite per append (O(file) copy, atomic rename kept) —
    /// switch to a streaming WAL layout if append throughput ever matters.
    pub async fn append_file(&self, path: &str, data: &[u8]) -> Result<(), JsValue> {
        self.with_write_lock(path, self.append_file_unlocked(path, data))
            .await
    }

    /// `append_file` body — runs while the caller holds the per-file write
    /// lock. Calls `write_file_unlocked` directly: re-acquiring the same
    /// lock from this context would deadlock.
    async fn append_file_unlocked(&self, path: &str, data: &[u8]) -> Result<(), JsValue> {
        // Pre-flight quota check (best-effort).
        let _ = self.check_quota_before_write(data.len() as u64).await;

        let mut buf = self.read_file(path).await?.unwrap_or_default();
        buf.extend_from_slice(data);

        // Catch QuotaExceededError from the write and enrich with quota info.
        match self.write_file_unlocked(path, &buf).await {
            Ok(()) => Ok(()),
            Err(e) if is_quota_exceeded_error(&e) => {
                let quota_info = self.estimate_quota().await.ok();
                Err(QuotaExceededError::new(
                    format!(
                        "QuotaExceededError appending to '{}': {}",
                        path,
                        js_sys::Error::from(e)
                            .message()
                            .as_string()
                            .unwrap_or_default()
                    ),
                    quota_info,
                )
                .to_js_value())
            }
            Err(e) => Err(e),
        }
    }

    /// Return the raw JS directory handle (for advanced use).
    pub fn dir_handle(&self) -> &JsValue {
        &self.dir_handle
    }

    /// Check whether OPFS is available in the current environment.
    pub fn is_available() -> bool {
        storage_manager()
            .and_then(|s| Reflect::get(&s, &"getDirectory".into()).ok())
            .is_some_and(|v| v.is_function())
    }

    /// Request persistent (eviction-resistant) origin storage via
    /// `navigator.storage.persist()`.
    ///
    /// Returns [`StoragePersistStatus::Unsupported`] without panicking when
    /// `navigator.storage` or `persist()` is unavailable (e.g. Node.js, older
    /// Safari, insecure contexts).
    pub async fn request_persist() -> Result<StoragePersistStatus, JsValue> {
        call_storage_bool("persist").await
    }

    /// Query whether origin storage is currently persistent via
    /// `navigator.storage.persisted()`.
    ///
    /// Returns [`StoragePersistStatus::Unsupported`] without panicking when
    /// `navigator.storage` or `persisted()` is unavailable.
    pub async fn is_persisted() -> Result<StoragePersistStatus, JsValue> {
        call_storage_bool("persisted").await
    }

    /// Query storage usage and quota via `navigator.storage.estimate()` without
    /// requiring an open OPFS directory handle.
    pub async fn estimate_storage_quota() -> Result<QuotaInfo, JsValue> {
        let storage = storage_manager()
            .ok_or_else(|| JsValue::from_str("navigator.storage is unavailable"))?;
        let estimate_fn = get_fn(&storage, "estimate")?;
        let promise = estimate_fn
            .apply(&storage, &js_sys::Array::new())?
            .dyn_into::<Promise>()
            .map_err(|_| JsValue::from_str("expected Promise from storage.estimate()"))?;
        let result = wasm_bindgen_futures::JsFuture::from(promise).await?;
        let usage = Reflect::get(&result, &"usage".into())?
            .as_f64()
            .unwrap_or(0.0) as u64;
        let quota = Reflect::get(&result, &"quota".into())
            .ok()
            .and_then(|v| v.as_f64())
            .map(|q| q as u64);
        let usage_ratio = quota.map(|q| if q > 0 { usage as f64 / q as f64 } else { 0.0 });
        Ok(QuotaInfo {
            usage,
            quota,
            usage_ratio,
        })
    }

    /// Check if writing `additional_bytes` would likely exceed the origin quota
    /// without requiring an open OPFS directory handle.
    pub async fn check_storage_quota(additional_bytes: u64) -> Result<(), JsValue> {
        let info = Self::estimate_storage_quota().await?;
        if let Some(quota) = info.quota {
            let projected = info.usage.saturating_add(additional_bytes);
            if projected > quota {
                let msg = format!(
                    "QuotaExceededError: projected write of {} bytes would exceed quota ({} / {} bytes, {:.1}% used)",
                    additional_bytes,
                    info.usage,
                    quota,
                    info.usage_ratio.unwrap_or(0.0) * 100.0
                );
                return Err(QuotaExceededError::new(msg, Some(info)).to_js_value());
            }
            // Warn if near limit (90%) but don't block.
            if info.is_near_limit() {
                console_warn(&format!(
                    "Storage quota near limit: {} (projected after write: {:.1}%)",
                    info.describe(),
                    (projected as f64 / quota as f64) * 100.0
                ));
            }
        }
        Ok(())
    }

    /// Query the current storage usage and quota via `navigator.storage.estimate()`.
    ///
    /// Returns `QuotaInfo` with usage, quota (if available), and usage ratio.
    /// This is a best-effort check; some browsers may not support `estimate()` or
    /// may return `quota: null` for unlimited storage.
    pub async fn estimate_quota(&self) -> Result<QuotaInfo, JsValue> {
        Self::estimate_storage_quota().await
    }

    /// Check if a write of `additional_bytes` would likely exceed quota.
    ///
    /// Performs a quick `estimate()` check and returns a `QuotaExceededError`
    /// if the projected usage would exceed the reported quota. Logs a warning
    /// when current usage is at or above 90%.
    pub async fn check_quota_before_write(&self, additional_bytes: u64) -> Result<(), JsValue> {
        Self::check_storage_quota(additional_bytes).await
    }
}

#[cfg(all(test, target_arch = "wasm32"))]
mod tests {
    use super::*;
    use wasm_bindgen_test::wasm_bindgen_test;

    struct NavigatorStorageGuard {
        nav: Option<JsValue>,
        had_own: bool,
        prev: JsValue,
    }

    impl NavigatorStorageGuard {
        fn set(value: JsValue) -> Self {
            let global = js_sys::global();
            let nav = Reflect::get(&global, &"navigator".into())
                .ok()
                .filter(|v| !v.is_null() && !v.is_undefined());
            if let Some(ref nav_obj) = nav {
                let has_own = js_sys::Function::new_with_args(
                    "nav",
                    "return Object.prototype.hasOwnProperty.call(nav, 'storage');",
                )
                .call1(&JsValue::undefined(), nav_obj)
                .ok()
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
                let prev = Reflect::get(nav_obj, &"storage".into()).unwrap_or(JsValue::UNDEFINED);
                let _ = js_sys::Function::new_with_args(
                    "nav, val",
                    "Object.defineProperty(nav, 'storage', { value: val, configurable: true, writable: true });",
                )
                .call2(&JsValue::undefined(), nav_obj, &value);
                Self {
                    nav,
                    had_own: has_own,
                    prev,
                }
            } else {
                let nav_obj = js_sys::Object::new();
                let _ = Reflect::set(&nav_obj, &"storage".into(), &value);
                let _ = Reflect::set(&global, &"navigator".into(), &nav_obj);
                Self {
                    nav: None,
                    had_own: false,
                    prev: JsValue::UNDEFINED,
                }
            }
        }
    }

    impl Drop for NavigatorStorageGuard {
        fn drop(&mut self) {
            if let Some(ref nav_obj) = self.nav {
                if self.had_own {
                    let _ = js_sys::Function::new_with_args(
                        "nav, val",
                        "Object.defineProperty(nav, 'storage', { value: val, configurable: true, writable: true });",
                    )
                    .call2(&JsValue::undefined(), nav_obj, &self.prev);
                } else {
                    let _ = js_sys::Function::new_with_args("nav", "delete nav.storage;")
                        .call1(&JsValue::undefined(), nav_obj);
                }
            } else {
                let global = js_sys::global();
                let _ = js_sys::Function::new_with_args("g", "delete g.navigator;")
                    .call1(&JsValue::undefined(), &global);
            }
        }
    }

    fn make_mock_storage(script: &str) -> JsValue {
        js_sys::Function::new_no_args(script)
            .call0(&JsValue::undefined())
            .unwrap_or(JsValue::UNDEFINED)
    }

    #[wasm_bindgen_test]
    fn test_quota_info_near_limit_and_describe() {
        let low = QuotaInfo {
            usage: 50,
            quota: Some(100),
            usage_ratio: Some(0.5),
        };
        assert!(!low.is_near_limit());
        assert!(low.describe().contains("50 / 100 bytes"));
        assert!(low.describe().contains("50.0%"));

        let high = QuotaInfo {
            usage: 90,
            quota: Some(100),
            usage_ratio: Some(0.9),
        };
        assert!(high.is_near_limit());

        let unknown = QuotaInfo {
            usage: 42,
            quota: None,
            usage_ratio: None,
        };
        assert!(!unknown.is_near_limit());
        assert_eq!(unknown.describe(), "Storage: 42 bytes (quota unknown)");
    }

    #[wasm_bindgen_test]
    fn test_quota_exceeded_error_shape() {
        let err = QuotaExceededError::new(
            "full".into(),
            Some(QuotaInfo {
                usage: 95,
                quota: Some(100),
                usage_ratio: Some(0.95),
            }),
        );
        let js = err.to_js_value();
        assert_eq!(
            Reflect::get(&js, &"name".into())
                .ok()
                .and_then(|v| v.as_string())
                .as_deref(),
            Some("QuotaExceededError")
        );
        assert_eq!(
            Reflect::get(&js, &"message".into())
                .ok()
                .and_then(|v| v.as_string())
                .as_deref(),
            Some("full")
        );
        let qi = Reflect::get(&js, &"quotaInfo".into()).unwrap_or(JsValue::UNDEFINED);
        assert_eq!(
            Reflect::get(&qi, &"usage".into())
                .ok()
                .and_then(|v| v.as_f64()),
            Some(95.0)
        );
        assert_eq!(
            Reflect::get(&qi, &"quota".into())
                .ok()
                .and_then(|v| v.as_f64()),
            Some(100.0)
        );
    }

    #[wasm_bindgen_test]
    async fn test_persist_unsupported_when_storage_missing_or_partial() {
        {
            let _guard = NavigatorStorageGuard::set(JsValue::UNDEFINED);
            assert!(!OpfsStorage::is_available());
            assert_eq!(
                OpfsStorage::request_persist().await.ok(),
                Some(StoragePersistStatus::Unsupported)
            );
            assert_eq!(
                OpfsStorage::is_persisted().await.ok(),
                Some(StoragePersistStatus::Unsupported)
            );
        }
        {
            let _guard = NavigatorStorageGuard::set(js_sys::Object::new().into());
            assert!(!OpfsStorage::is_available());
            assert_eq!(
                OpfsStorage::request_persist().await.ok(),
                Some(StoragePersistStatus::Unsupported)
            );
            assert_eq!(
                OpfsStorage::is_persisted().await.ok(),
                Some(StoragePersistStatus::Unsupported)
            );
        }
    }

    #[wasm_bindgen_test]
    async fn test_persist_granted_and_denied() {
        let granted = make_mock_storage(
            "return { persist: () => Promise.resolve(true), persisted: () => Promise.resolve(true) };",
        );
        {
            let _guard = NavigatorStorageGuard::set(granted);
            let p = OpfsStorage::request_persist().await.ok();
            let q = OpfsStorage::is_persisted().await.ok();
            assert_eq!(p, Some(StoragePersistStatus::Granted));
            assert_eq!(q, Some(StoragePersistStatus::Granted));
            assert!(p.is_some_and(|s| s.is_granted()));
        }

        let denied = make_mock_storage(
            "return { persist: () => Promise.resolve(false), persisted: () => Promise.resolve(false) };",
        );
        {
            let _guard = NavigatorStorageGuard::set(denied);
            assert_eq!(
                OpfsStorage::request_persist().await.ok(),
                Some(StoragePersistStatus::Denied)
            );
            assert_eq!(
                OpfsStorage::is_persisted().await.ok(),
                Some(StoragePersistStatus::Denied)
            );
        }
    }

    #[wasm_bindgen_test]
    async fn test_estimate_and_check_storage_quota_mocked() {
        let mock = make_mock_storage(
            "return { estimate: () => Promise.resolve({ usage: 920, quota: 1000 }) };",
        );
        let _guard = NavigatorStorageGuard::set(mock);

        let info = match OpfsStorage::estimate_storage_quota().await {
            Ok(i) => i,
            Err(e) => panic!("estimate_storage_quota failed: {e:?}"),
        };
        assert_eq!(info.usage, 920);
        assert_eq!(info.quota, Some(1000));
        assert!(info.is_near_limit());

        // Within quota (920 + 50 <= 1000) succeeds even with near-limit warning.
        assert!(OpfsStorage::check_storage_quota(50).await.is_ok());

        // Over quota (920 + 100 > 1000) returns structured QuotaExceededError.
        let err = match OpfsStorage::check_storage_quota(100).await {
            Ok(()) => panic!("expected QuotaExceededError"),
            Err(e) => e,
        };
        assert!(is_quota_exceeded_error(&err));
    }
}
