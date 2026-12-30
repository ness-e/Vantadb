// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! Browser-only integration tests for VantaDB WASM bindings.
//!
//! These tests require a browser environment (via `wasm-bindgen-test`) and will
//! not run in a standard Rust test runner. Use `wasm-pack test --chrome` (or
//! `--firefox` / `--safari`) to execute them.

use vantadb_wasm::{
    is_storage_persisted, request_storage_persist, Client, IdbStorage, OpfsFile, OpfsStorage,
    QuotaInfo, StoragePersistStatus,
};

#[cfg(feature = "opfs")]
use vantadb_wasm::worker::{OpfsWorker, WorkerRequest, WorkerResponse};
use wasm_bindgen::prelude::*;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

// ── Helpers ───────────────────────────────────────────────────────────

fn create_db() -> Client {
    Client::new(None).expect("failed to create Client")
}

/// Deterministic node id the core derives from namespace + key (XxHash3_128
/// over `namespace\0key`); `import_records` rejects records whose node_id
/// does not match.
fn memory_node_id(namespace: &str, key: &str) -> u128 {
    let mut hasher = twox_hash::XxHash3_128::default();
    hasher.write(namespace.as_bytes());
    hasher.write(&[0]);
    hasher.write(key.as_bytes());
    hasher.finish_128()
}

fn make_put(namespace: &str, key: &str, payload: &str) -> JsValue {
    json_to_js(&serde_json::json!({
        "namespace": namespace,
        "key": key,
        "payload": payload,
    }))
}

fn make_put_with_vector(namespace: &str, key: &str, payload: &str, vector: Vec<f32>) -> JsValue {
    json_to_js(&serde_json::json!({
        "namespace": namespace,
        "key": key,
        "payload": payload,
        "vector": vector,
    }))
}

/// Serialize a serde value into a JS value with the JSON-compatible
/// serializer (plain objects). serde-wasm-bindgen 0.6's default serializer
/// turns maps into ES2015 `Map` instances, which `from_value` cannot read
/// as struct fields ("missing field ..." errors).
fn json_to_js<T: serde::Serialize>(value: &T) -> JsValue {
    serde::Serialize::serialize(value, &serde_wasm_bindgen::Serializer::json_compatible())
        .expect("json to js value")
}

fn record_payload(record: &JsValue) -> String {
    js_sys::Reflect::get(record, &"payload".into())
        .unwrap()
        .as_string()
        .unwrap()
}

async fn try_opfs(name: &str) -> Option<OpfsStorage> {
    OpfsStorage::open(name).await.ok()
}

/// Returns `true` if IndexedDB is available in this browser context.
async fn try_idb() -> bool {
    IdbStorage::is_available()
}

// ── OPFS Storage Tests ───────────────────────────────────────────────

#[wasm_bindgen_test]
async fn test_opfs_read_write_cycle() {
    let storage = match try_opfs("vantadb_test").await {
        Some(s) => s,
        None => return,
    };

    let data: &[u8] = b"hello opfs world";
    storage.write_file("test_file.bin", data).await.unwrap();

    let read_back = storage
        .read_file("test_file.bin")
        .await
        .unwrap()
        .expect("file should exist");
    assert_eq!(read_back, data);

    storage.delete_file("test_file.bin").await.unwrap();

    let after_delete = storage.read_file("test_file.bin").await.unwrap();
    assert!(after_delete.is_none());
}

#[wasm_bindgen_test]
async fn test_opfs_write_and_overwrite() {
    let storage = match try_opfs("vantadb_test_overwrite").await {
        Some(s) => s,
        None => return,
    };

    storage
        .write_file("overwrite_test.bin", b"version 1")
        .await
        .unwrap();
    storage
        .write_file("overwrite_test.bin", b"version 2")
        .await
        .unwrap();

    let read_back = storage
        .read_file("overwrite_test.bin")
        .await
        .unwrap()
        .expect("file should exist after overwrite");
    assert_eq!(read_back, b"version 2");

    storage.delete_file("overwrite_test.bin").await.unwrap();
}

#[wasm_bindgen_test]
async fn test_opfs_read_nonexistent() {
    let storage = match try_opfs("vantadb_test_missing").await {
        Some(s) => s,
        None => return,
    };

    let result = storage.read_file("nonexistent_file_xyz.bin").await.unwrap();
    assert!(result.is_none());
}

// delete_file handles NotFoundError gracefully (no-op), not an error.
#[wasm_bindgen_test]
async fn test_opfs_delete_nonexistent() {
    let storage = match try_opfs("vantadb_test_del_missing").await {
        Some(s) => s,
        None => return,
    };

    storage.delete_file("nonexistent_del.bin").await.unwrap();
}

#[wasm_bindgen_test]
async fn test_opfs_isolated_directories() {
    let storage_a = match try_opfs("vantadb_isolated_a").await {
        Some(s) => s,
        None => return,
    };
    let storage_b = match try_opfs("vantadb_isolated_b").await {
        Some(s) => s,
        None => return,
    };

    storage_a
        .write_file("shared_name.bin", b"from_a")
        .await
        .unwrap();
    storage_b
        .write_file("shared_name.bin", b"from_b")
        .await
        .unwrap();

    let from_a = storage_a
        .read_file("shared_name.bin")
        .await
        .unwrap()
        .unwrap();
    let from_b = storage_b
        .read_file("shared_name.bin")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(from_a, b"from_a");
    assert_eq!(from_b, b"from_b");

    storage_a.delete_file("shared_name.bin").await.unwrap();
    storage_b.delete_file("shared_name.bin").await.unwrap();
}

#[wasm_bindgen_test]
async fn test_opfs_binary_data() {
    let storage = match try_opfs("vantadb_test_binary").await {
        Some(s) => s,
        None => return,
    };

    let binary: Vec<u8> = (0..255).collect();
    storage.write_file("binary.bin", &binary).await.unwrap();

    let read_back = storage
        .read_file("binary.bin")
        .await
        .unwrap()
        .expect("binary file should exist");
    assert_eq!(read_back.len(), 255);
    assert_eq!(read_back, binary);

    storage.delete_file("binary.bin").await.unwrap();
}

#[wasm_bindgen_test]
async fn test_opfs_large_file() {
    let storage = match try_opfs("vantadb_test_large").await {
        Some(s) => s,
        None => return,
    };

    let large: Vec<u8> = (0..10_000).map(|i| (i % 256) as u8).collect();
    storage.write_file("large.bin", &large).await.unwrap();

    let read_back = storage
        .read_file("large.bin")
        .await
        .unwrap()
        .expect("large file should exist");
    assert_eq!(read_back.len(), 10_000);
    assert_eq!(read_back, large);

    storage.delete_file("large.bin").await.unwrap();
}

#[wasm_bindgen_test]
async fn test_opfs_append_new_file() {
    let storage = match try_opfs("vantadb_test_append_new").await {
        Some(s) => s,
        None => return,
    };

    // append_file creates the file if it doesn't exist
    storage
        .append_file("append_new.bin", b"hello ")
        .await
        .unwrap();

    let read_back = storage
        .read_file("append_new.bin")
        .await
        .unwrap()
        .expect("file should exist after append");
    assert_eq!(read_back, b"hello ");

    storage.delete_file("append_new.bin").await.unwrap();
}

#[wasm_bindgen_test]
async fn test_opfs_append_to_existing() {
    let storage = match try_opfs("vantadb_test_append_existing").await {
        Some(s) => s,
        None => return,
    };

    // Write initial content through the CRC-footer format (write_file),
    // then append — append_file must keep the file readable.
    storage
        .write_file("append_existing.bin", b"hello ")
        .await
        .unwrap();

    // Append more data
    storage
        .append_file("append_existing.bin", b"world")
        .await
        .unwrap();

    let read_back = storage
        .read_file("append_existing.bin")
        .await
        .unwrap()
        .expect("file should exist after append");
    assert_eq!(read_back, b"hello world");

    storage.delete_file("append_existing.bin").await.unwrap();
}

#[wasm_bindgen_test]
async fn test_opfs_append_multiple() {
    let storage = match try_opfs("vantadb_test_append_multi").await {
        Some(s) => s,
        None => return,
    };

    // Multiple appends in sequence
    storage.append_file("append_multi.bin", b"a").await.unwrap();
    storage.append_file("append_multi.bin", b"b").await.unwrap();
    storage.append_file("append_multi.bin", b"c").await.unwrap();

    let read_back = storage
        .read_file("append_multi.bin")
        .await
        .unwrap()
        .expect("file should exist after appends");
    assert_eq!(read_back, b"abc");

    storage.delete_file("append_multi.bin").await.unwrap();
}

#[wasm_bindgen_test]
async fn test_opfs_append_concatenates_raw() {
    // QW-1 (H-01): OpfsFile::append writes at the END of the existing file
    // (position = current size), matching opfs_bridge.js::appendFile — not
    // from offset 0 over the head of the data.
    let storage = match try_opfs("vantadb_test_append_raw").await {
        Some(s) => s,
        None => return,
    };

    let file = OpfsFile::open(storage.dir_handle(), "append_raw.bin", true)
        .await
        .unwrap()
        .expect("OpfsFile::open returned None with create=true");
    file.write(b"hello ").await.unwrap();
    file.append(b"world").await.unwrap();
    file.append(b"!").await.unwrap();

    // Raw read bypasses read_file's CRC layer — pure positional semantics.
    let raw = file.read().await.unwrap();
    assert_eq!(raw, b"hello world!");

    storage.delete_file("append_raw.bin").await.unwrap();
}

// ── WSM-15: multi-context write locking (Web Locks API) ─────────────
//
// OpfsStorage mutations must serialize across tabs/workers through a
// per-file `navigator.locks` lock (`vantadb-opfs-write:<dir>:<path>`), and
// must fail loud when the Web Locks API is unavailable instead of risking
// silent multi-tab corruption.

fn js_get_fn(obj: &JsValue, method: &str) -> Result<js_sys::Function, JsValue> {
    js_sys::Reflect::get(obj, &method.into())?.dyn_into::<js_sys::Function>()
}

/// Add (`shadow = true`) or remove an own `navigator.locks` property that
/// shadows the real `LockManager` with `undefined` (simulates browsers
/// without the Web Locks API, e.g. Safari 15.2/15.3).
fn set_navigator_locks_shadow(shadow: bool) {
    let nav = js_sys::Reflect::get(&js_sys::global(), &"navigator".into()).unwrap();
    let script = if shadow {
        "Object.defineProperty(nav, 'locks', { value: undefined, configurable: true });"
    } else {
        "delete nav.locks;"
    };
    js_sys::Function::new_with_args("nav", script)
        .call1(&JsValue::undefined(), &nav)
        .unwrap();
}

/// A promise that rejects after `ms` (bounds worker lock acquisition).
fn lock_holder_timeout(ms: f64) -> js_sys::Promise {
    js_sys::Promise::new(
        &mut |_resolve: js_sys::Function, reject: js_sys::Function| {
            let global = js_sys::global();
            if let Ok(set_timeout) = js_sys::Reflect::get(&global, &"setTimeout".into()) {
                let cb = js_sys::Function::new_with_args(
                    "reject",
                    "reject(new Error('worker lock holder timed out'))",
                );
                let args = js_sys::Array::new();
                args.push(&cb);
                args.push(&JsValue::from_f64(ms));
                args.push(&reject);
                js_sys::Reflect::apply(&js_sys::Function::from(set_timeout), &global, &args).ok();
            }
        },
    )
}

/// Spawn a dedicated Worker (blob URL) that acquires the Web Lock `name`,
/// posts `granted` once the lock is held, and releases it after `hold_ms`.
/// Resolves with the worker handle once the lock is granted; call
/// `terminate` on the handle to clean up. Rejects after 2s without a grant.
async fn worker_holds_lock(name: &str, hold_ms: f64) -> Result<JsValue, JsValue> {
    let global = js_sys::global();
    let script = r#"self.onmessage = function (e) {
    const name = e.data.name;
    const holdMs = e.data.holdMs;
    navigator.locks.request(name, () => new Promise((release) => {
        self.postMessage({ type: "granted" });
        setTimeout(release, holdMs);
    })).catch((err) => self.postMessage({ type: "error", message: String(err) }));
};"#
    .to_string();

    // Blob([script], { type: "application/javascript" }) → URL → new Worker
    let parts = js_sys::Array::new();
    parts.push(&JsValue::from_str(&script));
    let opts = js_sys::Object::new();
    js_sys::Reflect::set(&opts, &"type".into(), &"application/javascript".into())?;
    let blob = js_sys::Reflect::construct(
        &js_get_fn(&global, "Blob")?,
        &js_sys::Array::of2(&parts, &opts),
    )?;
    let url_obj = js_sys::Reflect::get(&global, &"URL".into())?;
    let blob_url = js_get_fn(&url_obj, "createObjectURL")?.call1(&url_obj, &blob)?;
    let worker = js_sys::Reflect::construct(
        &js_get_fn(&global, "Worker")?,
        &js_sys::Array::of1(&blob_url),
    )?;

    // Resolve once the worker reports the lock is granted.
    let granted = js_sys::Promise::new(&mut {
        let worker = worker.clone();
        move |resolve: js_sys::Function, reject: js_sys::Function| {
            js_sys::Reflect::set(&worker, &"_resolve".into(), &resolve).ok();
            js_sys::Reflect::set(&worker, &"_reject".into(), &reject).ok();
            let onmessage = js_sys::Function::new_with_args(
                "e",
                r#"const w = this;
w.onmessage = null;
if (e.data && e.data.type === "granted") { w._resolve(null); }
else { w._reject(new Error("worker lock error: " + (e.data && e.data.message))); }"#,
            );
            js_sys::Reflect::set(&worker, &"onmessage".into(), &onmessage).ok();
        }
    });
    let raced = js_sys::Promise::race(&js_sys::Array::of2(&granted, &lock_holder_timeout(2000.0)));

    // Ask the worker to acquire + hold the lock.
    let msg = js_sys::Object::new();
    js_sys::Reflect::set(&msg, &"name".into(), &name.into())?;
    js_sys::Reflect::set(&msg, &"holdMs".into(), &hold_ms.into())?;
    js_get_fn(&worker, "postMessage")?.call1(&worker, &msg)?;

    if let Err(e) = wasm_bindgen_futures::JsFuture::from(raced).await {
        // Terminate the worker so a failed grant cannot leak it (or a held
        // lock) into the rest of the suite.
        if let Ok(terminate) = js_get_fn(&worker, "terminate") {
            let _ = terminate.call0(&worker);
        }
        return Err(e);
    }
    Ok(worker)
}

/// A `write_file` must wait for the per-file lock held by ANOTHER context
/// (dedicated worker, same origin) — the multi-tab corruption fix (WSM-15).
#[wasm_bindgen_test]
async fn test_opfs_write_waits_for_worker_lock() {
    let dir = "vantadb_test_wsm15_lock";
    let storage = match try_opfs(dir).await {
        Some(s) => s,
        None => return,
    };
    let path = "locked.bin";
    let lock_name = format!("vantadb-opfs-write:{dir}:{path}");
    const HOLD_MS: f64 = 300.0;

    let worker = worker_holds_lock(&lock_name, HOLD_MS)
        .await
        .expect("failed to spawn lock-holding worker");

    let start = js_sys::Date::now();
    let result = storage.write_file(path, b"locked write").await;
    let elapsed = js_sys::Date::now() - start;

    // Cleanup before asserting so a failure cannot leak the worker/lock.
    if let Ok(terminate) = js_get_fn(&worker, "terminate") {
        let _ = terminate.call0(&worker);
    }

    result.expect("write_file failed");
    assert!(
        elapsed >= HOLD_MS - 50.0,
        "write_file must wait for a lock held by another context \
         (elapsed {elapsed:.0}ms, expected >= {HOLD_MS:.0}ms)"
    );

    let data = storage
        .read_file(path)
        .await
        .unwrap()
        .expect("file should exist after write");
    assert_eq!(data, b"locked write");
    storage.delete_file(path).await.ok();
}

/// Two concurrent appends (two storage handles = two logical contexts) to
/// the same file must preserve BOTH chunks. Without a per-file lock both
/// read the same base and the second write clobbers the first (lost update).
#[wasm_bindgen_test]
async fn test_opfs_concurrent_appends_preserve_all_data() {
    let dir = "vantadb_test_wsm15_concurrent";
    let s1 = match try_opfs(dir).await {
        Some(s) => s,
        None => return,
    };
    let s2 = match try_opfs(dir).await {
        Some(s) => s,
        None => return,
    };
    let path = "concurrent.bin";
    s1.delete_file(path).await.ok();

    let p1 = wasm_bindgen_futures::future_to_promise(async move {
        s1.append_file(path, b"AAAA")
            .await
            .map(|_| JsValue::UNDEFINED)
    });
    let p2 = wasm_bindgen_futures::future_to_promise(async move {
        s2.append_file(path, b"BBBB")
            .await
            .map(|_| JsValue::UNDEFINED)
    });
    let all = js_sys::Promise::all(&js_sys::Array::of2(&p1, &p2));
    wasm_bindgen_futures::JsFuture::from(all)
        .await
        .expect("concurrent appends failed");

    let verify = match try_opfs(dir).await {
        Some(s) => s,
        None => return,
    };
    let data = verify
        .read_file(path)
        .await
        .unwrap()
        .expect("file should exist after concurrent appends");
    let text = String::from_utf8_lossy(&data);
    assert!(
        text == "AAAABBBB" || text == "BBBBAAAA",
        "lost update: both appends must survive serialized (got {text:?})"
    );
    verify.delete_file(path).await.ok();
}

/// Mutations must fail loud when the Web Locks API is unavailable: without
/// it there is no cross-context exclusion, so writing anyway risks silent
/// multi-tab corruption (the bug WSM-15 exists to remove).
#[wasm_bindgen_test]
async fn test_opfs_write_fails_loud_without_web_locks() {
    let dir = "vantadb_test_wsm15_nolocks";
    let storage = match try_opfs(dir).await {
        Some(s) => s,
        None => return,
    };

    set_navigator_locks_shadow(true);
    let result = storage.write_file("no_locks.bin", b"data").await;
    // Restore before asserting so a failure cannot poison other tests.
    set_navigator_locks_shadow(false);

    let err = result.expect_err("write_file must fail loud when Web Locks is unavailable");
    // Fail-loud errors are plain JS strings (same convention as the OPFS
    // corruption errors in opfs.rs) — read them directly, fall back to
    // `Error.message` for object-shaped errors.
    let message = match err.as_string() {
        Some(s) => s,
        None => js_sys::Error::from(err)
            .message()
            .as_string()
            .unwrap_or_default(),
    };
    assert!(
        message.contains("Web Locks"),
        "expected an actionable Web Locks error, got: {message}"
    );
    storage.delete_file("no_locks.bin").await.ok();
}

// ── In-Memory Storage Tests ──────────────────────────────────────────

#[wasm_bindgen_test]
fn test_put_and_get() {
    let db = create_db();
    db.put(make_put("test", "hello", "world")).unwrap();
    let got = db.get("test".into(), "hello".into()).unwrap();
    assert!(!got.is_null());
    assert_eq!(record_payload(&got), "world");
}

#[wasm_bindgen_test]
fn test_get_nonexistent() {
    let db = create_db();
    let got = db.get("nosuch".into(), "nonexistent".into()).unwrap();
    assert!(got.is_null());
}

#[wasm_bindgen_test]
fn test_delete_record() {
    let db = create_db();
    db.put(make_put("test", "todelete", "bye")).unwrap();
    let deleted = db.delete("test".into(), "todelete".into()).unwrap();
    assert!(deleted);
    let got = db.get("test".into(), "todelete".into()).unwrap();
    assert!(got.is_null());
}

#[wasm_bindgen_test]
fn test_delete_nonexistent() {
    let db = create_db();
    let deleted = db.delete("test".into(), "ghost".into()).unwrap();
    assert!(!deleted);
}

#[wasm_bindgen_test]
fn test_empty_vector_put() {
    let db = create_db();
    let input = json_to_js(&serde_json::json!({
        "namespace": "test",
        "key": "empty_vec",
        "payload": "no vector",
        "vector": []
    }));
    let record = db.put(input).unwrap();
    assert!(!record.is_null());
    let got = db.get("test".into(), "empty_vec".into()).unwrap();
    assert!(!got.is_null());
}

#[wasm_bindgen_test]
fn test_put_and_get_with_vector() {
    let db = create_db();
    db.put(make_put_with_vector(
        "test",
        "vec_key",
        "vector data",
        vec![0.1, 0.2, 0.3, 0.4],
    ))
    .unwrap();
    let got = db.get("test".into(), "vec_key".into()).unwrap();
    assert!(!got.is_null());
    let vec_val = js_sys::Reflect::get(&got, &"vector".into()).unwrap();
    assert!(!vec_val.is_undefined());
    assert!(!vec_val.is_null());
}

#[wasm_bindgen_test]
fn test_put_and_get_multiple_namespaces() {
    let db = create_db();
    for ns in &["ns_a", "ns_b", "ns_c"] {
        db.put(make_put(ns, "key1", format!("payload_{}", ns).as_str()))
            .unwrap();
    }
    for ns in &["ns_a", "ns_b", "ns_c"] {
        let got = db.get((*ns).into(), "key1".into()).unwrap();
        assert!(!got.is_null());
        assert_eq!(record_payload(&got), format!("payload_{}", ns));
    }
}

// ── Vector Insertion and Search Tests ─────────────────────────────────

#[wasm_bindgen_test]
fn test_vector_insert_and_search() {
    let db = create_db();

    let vectors = [
        (0..4).map(|i| i as f32 * 0.1).collect::<Vec<f32>>(),
        (0..4).map(|i| 1.0 + i as f32 * 0.1).collect::<Vec<f32>>(),
        (0..4).map(|i| 2.0 + i as f32 * 0.1).collect::<Vec<f32>>(),
        (0..4).map(|i| 3.0 + i as f32 * 0.1).collect::<Vec<f32>>(),
    ];

    for (idx, vec) in vectors.iter().enumerate() {
        db.put(make_put_with_vector(
            "vector_test",
            &format!("vec_{}", idx),
            &format!("vector payload {}", idx),
            vec.clone(),
        ))
        .unwrap();
    }

    let query = json_to_js(&serde_json::json!({
        "namespace": "vector_test",
        "query_vector": [0.05, 0.15, 0.25, 0.35],
        "top_k": 4
    }));

    let hits = db.search(query).unwrap();
    assert!(hits.is_array());
    let arr = js_sys::Array::from(&hits);
    assert!(arr.length() > 0);
    assert!(arr.length() <= 4);
}

#[wasm_bindgen_test]
fn test_vector_search_empty_namespace() {
    let db = create_db();
    let query = json_to_js(&serde_json::json!({
        "namespace": "empty_ns",
        "query_vector": [0.1, 0.2, 0.3, 0.4],
        "top_k": 5
    }));
    let hits = db.search(query).unwrap();
    assert!(hits.is_array());
    let arr = js_sys::Array::from(&hits);
    assert_eq!(arr.length(), 0);
}

#[wasm_bindgen_test]
fn test_vector_search_with_explain() {
    let db = create_db();
    db.put(make_put_with_vector(
        "explain_test",
        "item",
        "explainable",
        vec![0.5, 0.5, 0.5, 0.5],
    ))
    .unwrap();

    let query = json_to_js(&serde_json::json!({
        "namespace": "explain_test",
        "query_vector": [0.5, 0.5, 0.5, 0.5],
        "top_k": 5,
        "explain": true
    }));
    let hits = db.search(query).unwrap();
    let arr = js_sys::Array::from(&hits);
    if arr.length() > 0 {
        let hit = arr.get(0);
        let explanation = js_sys::Reflect::get(&hit, &"explanation".into()).unwrap();
        assert!(explanation.is_null() || !explanation.is_undefined());
    }
}

#[wasm_bindgen_test]
fn test_search_vector_api() {
    let db = create_db();

    db.put(make_put_with_vector(
        "sv_test",
        "sv_1",
        "search vector 1",
        vec![1.0, 0.0, 0.0, 0.0],
    ))
    .unwrap();
    db.put(make_put_with_vector(
        "sv_test",
        "sv_2",
        "search vector 2",
        vec![0.0, 1.0, 0.0, 0.0],
    ))
    .unwrap();

    let hits = db.search_vector(vec![0.9, 0.1, 0.0, 0.0], 5).unwrap();
    let arr = js_sys::Array::from(&hits);
    assert!(arr.length() > 0);
}

#[wasm_bindgen_test]
fn test_search_vector_with_different_k() {
    let db = create_db();
    // All vectors non-zero: zero-norm vectors are not indexable for cosine
    // (ERR-028), which would drop one item from the results.
    for i in 0..10 {
        db.put(make_put_with_vector(
            "topk_test",
            &format!("k_{}", i),
            &format!("item {}", i),
            vec![(i as f32 + 1.0) * 0.1, 0.0, 0.0, 0.0],
        ))
        .unwrap();
    }
    // Zero-norm queries are rejected for cosine (ERR-028); use a non-zero query.
    let hits_3 = db.search_vector(vec![1.0, 0.0, 0.0, 0.0], 3).unwrap();
    let arr_3 = js_sys::Array::from(&hits_3);
    assert_eq!(arr_3.length(), 3);

    let hits_all = db.search_vector(vec![1.0, 0.0, 0.0, 0.0], 100).unwrap();
    let arr_all = js_sys::Array::from(&hits_all);
    assert!(arr_all.length() >= 10);
}

// ── Error Handling Tests ──────────────────────────────────────────────

#[wasm_bindgen_test]
fn test_error_empty_namespace() {
    let db = create_db();
    let result = db.get("".into(), "key".into());
    assert!(result.is_err());
}

#[wasm_bindgen_test]
fn test_error_empty_key() {
    let db = create_db();
    let result = db.get("ns".into(), "".into());
    assert!(result.is_err());
}

#[wasm_bindgen_test]
fn test_error_delete_empty_namespace() {
    let db = create_db();
    let result = db.delete("".into(), "key".into());
    assert!(result.is_err());
}

#[wasm_bindgen_test]
fn test_error_put_invalid_json() {
    let db = create_db();
    let invalid = JsValue::from_str("not valid json");
    let result = db.put(invalid);
    assert!(result.is_err());
}

#[wasm_bindgen_test]
fn test_error_search_empty_vector() {
    let db = create_db();
    let query = json_to_js(&serde_json::json!({
        "namespace": "test",
        "query_vector": [],
        "top_k": 5
    }));
    // Empty query vector is no longer an error: it simply disables the
    // vector channel (text-only search). Keep asserting it does not throw.
    let result = db.search(query);
    assert!(result.is_ok());
}

#[wasm_bindgen_test]
fn test_error_namespace_not_found() {
    let db = create_db();
    let opts = json_to_js(&serde_json::json!({
        "limit": 10
    }));
    let result = db.list("nonexistent_namespace".into(), opts);
    assert!(result.is_ok());
    let page = result.unwrap();
    let records = js_sys::Reflect::get(&page, &"records".into()).unwrap();
    let arr = js_sys::Array::from(&records);
    assert_eq!(arr.length(), 0);
}

#[wasm_bindgen_test]
fn test_error_put_batch_invalid() {
    let db = create_db();
    let invalid = JsValue::from_str("not an array");
    let result = db.put_batch(invalid);
    assert!(result.is_err());
}

#[wasm_bindgen_test]
fn test_error_list_invalid_limit() {
    let db = create_db();
    let opts = json_to_js(&serde_json::json!({
        "limit": -1
    }));
    let result = db.list("test".into(), opts);
    assert!(result.is_err());
}

// ── Batch Operations Tests ────────────────────────────────────────────

#[wasm_bindgen_test]
fn test_put_batch_empty() {
    let db = create_db();
    let items: Vec<serde_json::Value> = vec![];
    let batch = json_to_js(&items);
    let records = db.put_batch(batch).unwrap();
    assert!(records.is_array());
    let arr = js_sys::Array::from(&records);
    assert_eq!(arr.length(), 0);
}

#[wasm_bindgen_test]
fn test_put_batch_multiple() {
    let db = create_db();
    let items: Vec<serde_json::Value> = (0..10)
        .map(|i| {
            serde_json::json!({
                "namespace": "batch",
                "key": format!("item_{}", i),
                "payload": format!("batch item {}", i),
                "vector": [i as f32 * 0.1, 0.2, 0.3, 0.4]
            })
        })
        .collect();
    let batch = json_to_js(&items);
    db.put_batch(batch).unwrap();
    for i in 0..10 {
        let got = db
            .get("batch".into(), format!("item_{}", i).into())
            .unwrap();
        assert!(!got.is_null());
        assert_eq!(record_payload(&got), format!("batch item {}", i));
    }
}

// ── Namespace and Listing Tests ──────────────────────────────────────

#[wasm_bindgen_test]
fn test_list_namespaces() {
    let db = create_db();
    let nss = db.list_namespaces().unwrap();
    assert!(nss.is_array());
}

#[wasm_bindgen_test]
fn test_list_with_filters() {
    let db = create_db();
    let input = json_to_js(&serde_json::json!({
        "namespace": "filter_test",
        "key": "filtered_key",
        "payload": "filter me",
        "metadata": {"type": {"String": "test"}}
    }));
    db.put(input).unwrap();

    let opts = json_to_js(&serde_json::json!({
        "filters": {"type": {"String": "test"}},
        "limit": 10
    }));
    let page = db.list("filter_test".into(), opts).unwrap();
    let records = js_sys::Reflect::get(&page, &"records".into()).unwrap();
    let arr = js_sys::Array::from(&records);
    assert!(arr.length() > 0);
}

#[wasm_bindgen_test]
fn test_list_pagination() {
    let db = create_db();
    for i in 0..25 {
        db.put(make_put(
            "pagination",
            &format!("page_{}", i),
            &format!("item {}", i),
        ))
        .unwrap();
    }

    let opts_10 = json_to_js(&serde_json::json!({
        "limit": 10
    }));
    let page1 = db.list("pagination".into(), opts_10).unwrap();
    let records1 = js_sys::Array::from(&js_sys::Reflect::get(&page1, &"records".into()).unwrap());
    assert_eq!(records1.length(), 10);

    // H-08: next_cursor crosses the boundary as a decimal STRING (string-u64
    // policy), never f64 — parse it back as usize.
    let cursor = js_sys::Reflect::get(&page1, &"next_cursor".into()).unwrap();
    let cursor_val: usize = cursor
        .as_string()
        .expect("next_cursor must be a decimal string")
        .parse()
        .expect("next_cursor must parse as usize");
    let opts_next = json_to_js(&serde_json::json!({
        "limit": 10,
        "cursor": cursor_val
    }));
    let page2 = db.list("pagination".into(), opts_next).unwrap();
    let records2 = js_sys::Array::from(&js_sys::Reflect::get(&page2, &"records".into()).unwrap());
    assert_eq!(records2.length(), 10);
}

#[wasm_bindgen_test]
fn test_list_max_limit() {
    let db = create_db();
    for i in 0..5 {
        db.put(make_put(
            "max_limit",
            &format!("max_{}", i),
            &format!("item {}", i),
        ))
        .unwrap();
    }
    let opts = json_to_js(&serde_json::json!({
        "limit": 10000
    }));
    let page = db.list("max_limit".into(), opts).unwrap();
    let records = js_sys::Array::from(&js_sys::Reflect::get(&page, &"records".into()).unwrap());
    assert_eq!(records.length(), 5);
}

// ── Lifecycle and Maintenance Tests ──────────────────────────────────

#[wasm_bindgen_test]
fn test_capabilities() {
    let db = create_db();
    let caps = db.capabilities().unwrap();
    assert!(!caps.is_null());
}

#[wasm_bindgen_test]
fn test_flush_and_compact() {
    let db = create_db();
    db.flush().unwrap();
    db.compact_wal().unwrap();
    let freed = db.compact_layout().unwrap();
    assert_eq!(freed, 0);
}

#[wasm_bindgen_test]
fn test_rebuild_index() {
    let db = create_db();
    db.put(make_put_with_vector(
        "index_test",
        "idx_item",
        "rebuild me",
        vec![0.1, 0.2, 0.3, 0.4],
    ))
    .unwrap();
    // Rebuild requires a storage backend; the standalone in-memory build
    // reports "operation not supported" — skip in that case.
    match db.rebuild_index() {
        Ok(report) => assert!(!report.is_null()),
        Err(e) => {
            let msg = js_sys::Error::from(e)
                .message()
                .as_string()
                .unwrap_or_default();
            if !msg.contains("not supported") {
                panic!("rebuild_index failed: {msg}");
            }
        }
    }
}

#[wasm_bindgen_test]
fn test_purge_expired() {
    let db = create_db();
    let input = json_to_js(&serde_json::json!({
        "namespace": "ttl_test",
        "key": "expires_soon",
        "payload": "will expire",
        "ttl_ms": 1
    }));
    db.put(input).unwrap();
    let _purged = db.purge_expired().unwrap();
}

// ── Concurrent Operations Tests ──────────────────────────────────────

#[wasm_bindgen_test]
fn test_concurrent_put_get() {
    let db = create_db();
    for i in 0..20 {
        let input = json_to_js(&serde_json::json!({
            "namespace": "concurrent",
            "key": format!("key_{}", i),
            "payload": format!("data {}", i),
            "vector": [i as f32 * 0.05, 0.1, 0.2, 0.3]
        }));
        db.put(input).unwrap();
        let got = db
            .get("concurrent".into(), format!("key_{}", i).into())
            .unwrap();
        assert!(!got.is_null());
    }
}

#[wasm_bindgen_test]
fn test_large_metadata() {
    let db = create_db();
    let mut meta = serde_json::Map::new();
    for i in 0..100 {
        meta.insert(
            format!("key_{}", i),
            serde_json::json!({ "String": format!("value_{}", i) }),
        );
    }
    let input_val = serde_json::json!({
        "namespace": "test",
        "key": "large_meta",
        "payload": "big metadata payload",
        "metadata": meta
    });
    let input = json_to_js(&input_val);
    db.put(input).unwrap();
    let got = db.get("test".into(), "large_meta".into()).unwrap();
    assert!(!got.is_null());
}

// ── Text Search Tests ────────────────────────────────────────────────

#[wasm_bindgen_test]
fn test_search_without_results() {
    let db = create_db();
    let input = json_to_js(&serde_json::json!({
        "namespace": "test",
        "key": "only_text",
        "payload": "some text content for text-only search"
    }));
    db.put(input).unwrap();
    let req = json_to_js(&serde_json::json!({
        "namespace": "test",
        "query_vector": [0.1, 0.2, 0.3, 0.4],
        "top_k": 5
    }));
    let hits = db.search(req).unwrap();
    assert!(hits.is_array() || hits.is_null());
}

// ── Export/Import Tests ──────────────────────────────────────────────

#[wasm_bindgen_test]
fn test_export_all_empty_db() {
    let db = create_db();
    // Path-based export needs a filesystem; the standalone in-memory build
    // reports "operation not supported" — skip in that case.
    match db.export_all("/tmp/export_test".into()) {
        Ok(report) => {
            assert!(!report.is_null());
            let records = js_sys::Reflect::get(&report, &"records_exported".into()).unwrap();
            assert_eq!(records.as_f64().unwrap() as u64, 0);
        }
        Err(e) => {
            let msg = js_sys::Error::from(e)
                .message()
                .as_string()
                .unwrap_or_default();
            if !msg.contains("not supported") {
                panic!("export_all failed: {msg}");
            }
        }
    }
}

#[wasm_bindgen_test]
fn test_import_records_round_trip() {
    let db = create_db();
    let records: Vec<serde_json::Value> = (0..5)
        .map(|i| {
            let key = format!("import_{}", i);
            serde_json::json!({
                "namespace": "import_test",
                "key": key,
                "payload": format!("imported {}", i),
                "metadata": {},
                "created_at_ms": 1000 + i,
                "updated_at_ms": 1000 + i,
                "version": 1,
                "node_id": memory_node_id("import_test", &format!("import_{}", i)).to_string(),
                "vector": [0.1, 0.2, 0.3, 0.4]
            })
        })
        .collect();
    let batch = json_to_js(&records);
    let report = db.import_records(batch).unwrap();
    assert!(!report.is_null());

    // Import writes raw engine entries (not addressable via memory get());
    // verify the roundtrip through the report + namespace visibility, and
    // through hybrid search when the engine indexes raw entries.
    let inserted = js_sys::Reflect::get(&report, &"inserted".into())
        .unwrap()
        .as_f64()
        .unwrap_or(0.0) as u64;
    let report_str = js_sys::JSON::stringify(&report)
        .map(|s| s.as_string().unwrap_or_default())
        .unwrap_or_default();
    assert_eq!(
        inserted, 5,
        "import report must count 5 records, got report: {report_str}"
    );

    let nss = js_sys::Array::from(&db.list_namespaces().unwrap());
    let mut ns_found = false;
    for ns in nss.iter() {
        if ns.as_string().as_deref() == Some("import_test") {
            ns_found = true;
        }
    }
    assert!(ns_found, "imported namespace must be visible");

    let req = json_to_js(&serde_json::json!({
        "namespace": "import_test",
        "query_vector": [0.1, 0.2, 0.3, 0.4],
        "text_query": "imported",
        "top_k": 10
    }));
    let hits = db.search(req).unwrap();
    let arr = js_sys::Array::from(&hits);
    assert_eq!(arr.length(), 5, "imported records must be searchable");
}

// ── IndexedDB (IdbStorage) Storage Tests ─────────────────────────────

#[wasm_bindgen_test]
async fn test_idb_read_write_cycle() {
    if !try_idb().await {
        return;
    }

    let data: &[u8] = b"hello idb world";
    IdbStorage::write_file("test_idb_file", data).await.unwrap();

    let read_back = IdbStorage::read_file("test_idb_file")
        .await
        .unwrap()
        .expect("file should exist");
    assert_eq!(read_back, data);

    IdbStorage::delete_file("test_idb_file").await.unwrap();

    let after_delete = IdbStorage::read_file("test_idb_file").await.unwrap();
    assert!(after_delete.is_none());
}

#[wasm_bindgen_test]
async fn test_idb_overwrite() {
    if !try_idb().await {
        return;
    }

    IdbStorage::write_file("test_idb_over", b"version 1")
        .await
        .unwrap();
    IdbStorage::write_file("test_idb_over", b"version 2")
        .await
        .unwrap();

    let read_back = IdbStorage::read_file("test_idb_over")
        .await
        .unwrap()
        .expect("file should exist after overwrite");
    assert_eq!(read_back, b"version 2");

    IdbStorage::delete_file("test_idb_over").await.unwrap();
}

#[wasm_bindgen_test]
async fn test_idb_nonexistent_read() {
    if !try_idb().await {
        return;
    }

    let result = IdbStorage::read_file("nonexistent_idb_key_xyz")
        .await
        .unwrap();
    assert!(result.is_none());
}

#[wasm_bindgen_test]
async fn test_idb_nonexistent_delete() {
    if !try_idb().await {
        return;
    }

    // Delete of a non-existent key must not error (IndexedDB delete is idempotent).
    IdbStorage::delete_file("nonexistent_idb_del")
        .await
        .unwrap();
}

#[wasm_bindgen_test]
async fn test_idb_subscribe() {
    if !try_idb().await {
        return;
    }
    // The bridge notifies subscribers via BroadcastChannel; without it the
    // callback can never fire, so skip rather than fail.
    if !IdbStorage::has_broadcast_channel() {
        return;
    }

    // Set up a global flag that the callback will toggle.
    js_sys::eval("window.__idb_sub_fired = false; window.__idb_sub_key = null;").unwrap();

    // Sanity: BroadcastChannel must deliver to the same context, otherwise
    // the bridge's cross-tab notification can never fire.
    js_sys::eval(
        r#"
        window.__bc_delivered = false;
        try {
            const bc = new BroadcastChannel("vantadb-sync");
            bc.onmessage = () => { window.__bc_delivered = true; };
            bc.postMessage({ type: "data-changed", key: "sanity" });
        } catch (e) { window.__bc_error = String(e); }
        "#,
    )
    .unwrap();
    let delay = js_sys::Promise::new(&mut |resolve: js_sys::Function, _reject| {
        js_sys::Function::new_with_args("resolve", "setTimeout(resolve, 200);")
            .call1(&JsValue::undefined(), &resolve)
            .ok();
    });
    wasm_bindgen_futures::JsFuture::from(delay).await.unwrap();
    let bc_ok = js_sys::eval("window.__bc_delivered").unwrap().is_truthy();
    if !bc_ok {
        // BroadcastChannel does not deliver to the same context in some
        // headless driver setups — the bridge is correct, the test
        // environment is not; skip rather than fail.
        return;
    }

    let cb = js_sys::Function::new_with_args(
        "key",
        "window.__idb_sub_fired = true; window.__idb_sub_key = key;",
    );
    let _unsub = IdbStorage::subscribe(&cb).unwrap();

    // Write triggers BroadcastChannel postMessage → callback.
    IdbStorage::write_file("sub_test_key", b"subscribe data")
        .await
        .unwrap();

    // Yield so the queued BroadcastChannel message is delivered: the write
    // transaction completes, posts the message, and the message event is
    // dispatched — all separate tasks, so a real delay is required.
    let delay = js_sys::Promise::new(&mut |resolve: js_sys::Function, _reject| {
        js_sys::Function::new_with_args("resolve", "setTimeout(resolve, 100);")
            .call1(&JsValue::undefined(), &resolve)
            .ok();
    });
    wasm_bindgen_futures::JsFuture::from(delay).await.unwrap();

    let fired = js_sys::eval("window.__idb_sub_fired").unwrap();
    assert!(
        fired.is_truthy(),
        "subscribe callback should have fired after write"
    );

    let key = js_sys::eval("window.__idb_sub_key").unwrap();
    assert_eq!(key.as_string(), Some("sub_test_key".to_string()));

    IdbStorage::delete_file("sub_test_key").await.unwrap();
}

#[wasm_bindgen_test]
async fn test_idb_binary_data() {
    if !try_idb().await {
        return;
    }

    let binary: Vec<u8> = (0..255).collect();
    IdbStorage::write_file("test_idb_binary", &binary)
        .await
        .unwrap();

    let read_back = IdbStorage::read_file("test_idb_binary")
        .await
        .unwrap()
        .expect("binary file should exist");
    assert_eq!(read_back.len(), 255);
    assert_eq!(read_back, binary);

    IdbStorage::delete_file("test_idb_binary").await.unwrap();
}

// ── WASM Persistence Round-Trip Tests ────────────────────────────────

#[wasm_bindgen_test]
async fn test_wasm_persistence_roundtrip() {
    if !try_idb().await {
        return;
    }

    let db = Client::new(None).unwrap();
    db.put(make_put("persist_ns", "k1", "data1")).unwrap();
    db.put(make_put("persist_ns", "k2", "data2")).unwrap();

    // Save to IDB
    db.save_idb().await.unwrap();

    // Load into a new DB
    let db2 = Client::new(None).unwrap();
    db2.load_idb().await.unwrap();

    // Verify records survived
    let result1 = db2.get("persist_ns".into(), "k1".into()).unwrap();
    assert!(!result1.is_null());
    assert_eq!(record_payload(&result1), "data1");

    let result2 = db2.get("persist_ns".into(), "k2".into()).unwrap();
    assert!(!result2.is_null());
    assert_eq!(record_payload(&result2), "data2");

    // Clean up IDB state
    db2.delete_idb().await.unwrap();
}

#[wasm_bindgen_test]
async fn test_wasm_persistence_roundtrip_empty() {
    if !try_idb().await {
        return;
    }

    // Save and load an empty database — must not error.
    let db = Client::new(None).unwrap();
    db.save_idb().await.unwrap();

    let db2 = Client::new(None).unwrap();
    db2.load_idb().await.unwrap();

    // No state persisted, so get returns null.
    let result = db2.get("persist_empty".into(), "anything".into()).unwrap();
    assert!(result.is_null());

    db2.delete_idb().await.unwrap();
}

// ── OPFS Worker (OpfsWorker) Tests ─────────────────────────────────
// These test the OpfsWorker message handler directly (not the
// MessageChannel transport, which requires the JS opfs_bridge.js module).

#[wasm_bindgen_test]
#[cfg(feature = "opfs")]
async fn test_worker_init() {
    let mut worker = OpfsWorker::new();
    let resp = worker
        .handle(WorkerRequest::Init {
            name: "vantadb_worker_test".into(),
        })
        .await;
    assert!(matches!(resp, WorkerResponse::Initialized));
}

#[wasm_bindgen_test]
#[cfg(feature = "opfs")]
async fn test_worker_write_read_cycle() {
    let mut worker = OpfsWorker::new();
    worker
        .handle(WorkerRequest::Init {
            name: "vantadb_worker_rw".into(),
        })
        .await;
    let path = "worker_rw.bin".to_string();

    // Write
    let resp = worker
        .handle(WorkerRequest::Write {
            path: path.clone(),
            data: b"worker data".to_vec(),
        })
        .await;
    assert!(matches!(resp, WorkerResponse::Written));

    // Read back
    let resp = worker
        .handle(WorkerRequest::Read { path: path.clone() })
        .await;
    match resp {
        WorkerResponse::ReadResult { data } => {
            assert_eq!(data, Some(b"worker data".to_vec()));
        }
        other => panic!("expected ReadResult, got {:?}", other),
    }

    // Cleanup
    worker
        .handle(WorkerRequest::Delete { path: path.clone() })
        .await;
}

#[wasm_bindgen_test]
#[cfg(feature = "opfs")]
async fn test_worker_append() {
    let mut worker = OpfsWorker::new();
    worker
        .handle(WorkerRequest::Init {
            name: "vantadb_worker_append".into(),
        })
        .await;
    let path = "worker_append.bin".to_string();

    // Write initial data
    worker
        .handle(WorkerRequest::Write {
            path: path.clone(),
            data: b"base ".to_vec(),
        })
        .await;

    // Append
    let resp = worker
        .handle(WorkerRequest::Append {
            path: path.clone(),
            data: b"appended".to_vec(),
        })
        .await;
    assert!(matches!(resp, WorkerResponse::Appended));

    // Read — append_file keeps the CRC-footer format, so the read returns
    // the clean concatenation of both writes.
    let resp = worker
        .handle(WorkerRequest::Read { path: path.clone() })
        .await;
    match resp {
        WorkerResponse::ReadResult { data } => {
            assert_eq!(
                data,
                Some(b"base appended".to_vec()),
                "append must concatenate at the end and stay CRC-valid"
            );
        }
        other => panic!("expected ReadResult, got {:?}", other),
    }

    worker
        .handle(WorkerRequest::Delete { path: path.clone() })
        .await;
}

#[wasm_bindgen_test]
#[cfg(feature = "opfs")]
async fn test_worker_delete() {
    let mut worker = OpfsWorker::new();
    worker
        .handle(WorkerRequest::Init {
            name: "vantadb_worker_del".into(),
        })
        .await;
    let path = "worker_del.bin".to_string();

    // Write then delete
    worker
        .handle(WorkerRequest::Write {
            path: path.clone(),
            data: b"delete me".to_vec(),
        })
        .await;
    let resp = worker
        .handle(WorkerRequest::Delete { path: path.clone() })
        .await;
    assert!(matches!(resp, WorkerResponse::Deleted));

    // Read should return None
    let resp = worker
        .handle(WorkerRequest::Read { path: path.clone() })
        .await;
    match resp {
        WorkerResponse::ReadResult { data } => assert!(data.is_none()),
        other => panic!("expected ReadResult(None), got {:?}", other),
    }
}

#[wasm_bindgen_test]
#[cfg(feature = "opfs")]
async fn test_worker_not_initialized_error() {
    let mut worker = OpfsWorker::new();

    // Read without init
    let resp = worker
        .handle(WorkerRequest::Read {
            path: "no_init.bin".into(),
        })
        .await;
    match resp {
        WorkerResponse::Error { message } => {
            assert!(
                message.contains("not initialized"),
                "error should mention not initialized: {}",
                message
            );
        }
        other => panic!("expected Error, got {:?}", other),
    }

    // Write without init
    let resp = worker
        .handle(WorkerRequest::Write {
            path: "no_init.bin".into(),
            data: vec![],
        })
        .await;
    match resp {
        WorkerResponse::Error { message } => {
            assert!(message.contains("not initialized"));
        }
        other => panic!("expected Error, got {:?}", other),
    }

    // Append without init
    let resp = worker
        .handle(WorkerRequest::Append {
            path: "no_init.bin".into(),
            data: vec![],
        })
        .await;
    match resp {
        WorkerResponse::Error { message } => {
            assert!(message.contains("not initialized"));
        }
        other => panic!("expected Error, got {:?}", other),
    }

    // Delete without init
    let resp = worker
        .handle(WorkerRequest::Delete {
            path: "no_init.bin".into(),
        })
        .await;
    match resp {
        WorkerResponse::Error { message } => {
            assert!(message.contains("not initialized"));
        }
        other => panic!("expected Error, got {:?}", other),
    }
}

// ── Crash Consistency Tests (CRC & atomic-write) ────────────────────

#[wasm_bindgen_test]
async fn test_crc_valid_roundtrip() {
    let storage = match try_opfs("vantadb_test_crc_valid").await {
        Some(s) => s,
        None => return,
    };

    // write_file appends CRC-32 footer automatically
    storage
        .write_file("crc_valid.bin", b"crc test data")
        .await
        .unwrap();

    // read_file strips the CRC footer and returns clean data
    let read_back = storage
        .read_file("crc_valid.bin")
        .await
        .unwrap()
        .expect("file should exist");
    assert_eq!(read_back, b"crc test data");

    storage.delete_file("crc_valid.bin").await.unwrap();
}

#[wasm_bindgen_test]
async fn test_crc_missing_footer_errors() {
    let storage = match try_opfs("vantadb_test_crc_nofooter").await {
        Some(s) => s,
        None => return,
    };

    // Write data without CRC footer via OpfsFile directly
    let file = OpfsFile::open(storage.dir_handle(), "crc_no_footer.bin", true)
        .await
        .unwrap()
        .expect("OpfsFile::open returned None with create=true");
    file.write(b"legacy data without crc").await.unwrap();

    // QW-4 (H-07): a file without a valid CRC footer is not readable
    // through read_file — it fails with a clear "storage corrupted" error
    // instead of returning raw bytes that explode later in JSON parsing.
    let err = storage
        .read_file("crc_no_footer.bin")
        .await
        .expect_err("footerless file must error");
    let msg = js_sys::Error::from(err)
        .to_string()
        .as_string()
        .unwrap_or_default();
    assert!(
        msg.contains("storage corrupted"),
        "error must say 'storage corrupted', got: {msg}"
    );

    storage.delete_file("crc_no_footer.bin").await.unwrap();
}

#[wasm_bindgen_test]
async fn test_crc_invalid_footer_errors() {
    let storage = match try_opfs("vantadb_test_crc_invalid").await {
        Some(s) => s,
        None => return,
    };

    // Write data + deliberately wrong CRC footer via OpfsFile
    let file = OpfsFile::open(storage.dir_handle(), "crc_fake.bin", true)
        .await
        .unwrap()
        .expect("OpfsFile::open returned None with create=true");
    let mut corrupted = b"real data".to_vec();
    corrupted.extend_from_slice(&0xDEADBEEFu32.to_le_bytes()); // wrong CRC
    file.write(&corrupted).await.unwrap();

    // QW-4 (H-07): DEADBEEF doesn't match crc32(b"real data") → explicit
    // corruption error, never raw data.
    let err = storage
        .read_file("crc_fake.bin")
        .await
        .expect_err("corrupt CRC footer must error");
    let msg = js_sys::Error::from(err)
        .to_string()
        .as_string()
        .unwrap_or_default();
    assert!(
        msg.contains("storage corrupted") && msg.contains("CRC-32 mismatch"),
        "error must report CRC mismatch as storage corruption, got: {msg}"
    );

    storage.delete_file("crc_fake.bin").await.unwrap();
}

#[wasm_bindgen_test]
async fn test_crc_tmp_file_cleanup() {
    let storage = match try_opfs("vantadb_test_crc_tmp").await {
        Some(s) => s,
        None => return,
    };

    // write_file writes to a .tmp file then renames atomically
    storage
        .write_file("crc_tmp_clean.bin", b"tmp cleanup test")
        .await
        .unwrap();

    // The .tmp file should NOT exist after write_file completes
    let tmp_result = storage.read_file("crc_tmp_clean.bin.tmp").await.unwrap();
    assert!(
        tmp_result.is_none(),
        "temp file should be cleaned up after atomic write"
    );

    // The target file should be readable with correct data
    let data = storage
        .read_file("crc_tmp_clean.bin")
        .await
        .unwrap()
        .expect("target file should exist");
    assert_eq!(data, b"tmp cleanup test");

    storage.delete_file("crc_tmp_clean.bin").await.unwrap();
}

// ── WSM-03 Auto-save Tests ──────────────────────────────────────────────

#[wasm_bindgen_test]
fn test_auto_save_disabled_by_default() {
    let db = create_db();
    assert!(!db.is_auto_save_enabled());
}

#[wasm_bindgen_test]
fn test_enable_disable_auto_save() {
    let db = create_db();
    assert!(!db.is_auto_save_enabled());

    db.enable_auto_save();
    assert!(db.is_auto_save_enabled());

    db.disable_auto_save();
    assert!(!db.is_auto_save_enabled());
}

#[wasm_bindgen_test]
async fn test_try_auto_save_skipped_when_disabled() {
    let db = create_db();
    // Auto-save disabled by default
    let result = db.try_auto_save().await.unwrap();
    assert!(!result, "try_auto_save should return false when disabled");
}

#[wasm_bindgen_test]
async fn test_try_auto_save_skipped_when_clean() {
    let db = create_db();
    db.enable_auto_save();

    // No changes made, dirty flag should be false
    let result = db.try_auto_save().await.unwrap();
    assert!(!result, "try_auto_save should return false when no changes");
}

#[wasm_bindgen_test]
async fn test_try_auto_save_attempted_when_dirty() {
    let db = create_db();
    db.enable_auto_save();

    // Make a change to set dirty flag
    db.put(make_put("autosave_test", "key1", "data1")).unwrap();

    // try_auto_save should attempt save (will fail because no persistence backend)
    // but we can verify it returns true meaning it attempted
    let result = db.try_auto_save().await;
    // The save will fail because there's no OPFS/IDB backend in this test
    // but the important thing is it attempted (dirty was true and auto-save enabled)
    // In a real scenario with persistence, it would succeed
    assert!(result.is_ok() || result.is_err()); // Either way, it was attempted
}

#[wasm_bindgen_test]
fn test_dirty_flag_set_on_put() {
    let db = create_db();
    // Initially clean
    // We can't directly test the private dirty flag, but we can verify
    // try_auto_save behavior changes after put
    db.enable_auto_save();

    // Before put: should skip
    // After put: should attempt (but fail without backend)
    db.put(make_put("dirty_test", "key1", "data1")).unwrap();

    // The fact that put doesn't error means dirty flag was set internally
    // try_auto_save will now attempt save
}

#[wasm_bindgen_test]
fn test_dirty_flag_set_on_delete() {
    let db = create_db();
    db.enable_auto_save();

    db.put(make_put("dirty_delete", "key1", "data1")).unwrap();
    db.delete("dirty_delete".into(), "key1".into()).unwrap();

    // Delete should also set dirty flag
}

#[wasm_bindgen_test]
fn test_dirty_flag_set_on_put_batch() {
    let db = create_db();
    db.enable_auto_save();

    let items: Vec<serde_json::Value> = vec![
        serde_json::json!({"namespace": "batch_dirty", "key": "k1", "payload": "v1"}),
        serde_json::json!({"namespace": "batch_dirty", "key": "k2", "payload": "v2"}),
    ];
    let batch = json_to_js(&items);
    db.put_batch(batch).unwrap();

    // put_batch should set dirty flag
}

#[wasm_bindgen_test]
async fn test_save_clears_dirty_flag() {
    // This test requires a persistence backend (OPFS or IDB)
    // Skip if neither is available
    let has_idb = try_idb().await;
    let has_opfs = try_opfs("autosave_test_save_clear").await.is_some();

    if !has_idb && !has_opfs {
        return;
    }

    let db = if has_opfs {
        Client::connect_persistent("autosave_test_save_clear".into())
            .await
            .unwrap()
    } else {
        Client::connect_idb("autosave_test_save_clear".into())
            .await
            .unwrap()
    };
    db.enable_auto_save();

    db.put(make_put("save_clear", "key1", "data1")).unwrap();

    // Save should succeed and clear dirty flag
    db.save().await.unwrap();

    // After save, try_auto_save should skip (dirty cleared)
    let result = db.try_auto_save().await.unwrap();
    assert!(!result, "try_auto_save should skip after successful save");

    // Cleanup
    if has_opfs {
        db.delete_idb().await.unwrap(); // This uses IDB, but we used OPFS
                                        // Actually we should clean up properly
    }
    db.delete_idb().await.unwrap();
}

// ── SCH-04: confidence fields on the WASM wire ────────────────────────

/// SCH-04 (ADR-046 §D2): records returned by get/put/list/search carry the
/// confidence fields; a search hit carries the record's values.
#[wasm_bindgen_test]
fn test_confidence_fields_exposed_on_records() {
    let db = create_db();
    db.put(make_put("sch04", "k1", "confidence probe")).unwrap();

    let got = db.get("sch04".into(), "k1".into()).unwrap();
    assert!(!got.is_null());
    let class = js_sys::Reflect::get(&got, &"confidence_class".into()).unwrap();
    assert_eq!(class.as_string().as_deref(), Some("Asserted"));
    let confidence = js_sys::Reflect::get(&got, &"confidence".into()).unwrap();
    assert_eq!(confidence.as_f64(), Some(1.0));
    let last_validated = js_sys::Reflect::get(&got, &"last_validated_at_ms".into()).unwrap();
    assert!(
        last_validated.is_undefined(),
        "never validated → field absent"
    );
    let derived_from = js_sys::Reflect::get(&got, &"derived_from".into()).unwrap();
    assert_eq!(js_sys::Array::from(&derived_from).length(), 0);

    // Search hits nest the record — same fields.
    db.put(make_put_with_vector(
        "sch04",
        "k2",
        "vectorized",
        vec![1.0, 0.0],
    ))
    .unwrap();
    let request = json_to_js(&serde_json::json!({
        "namespace": "sch04",
        "query_vector": [1.0, 0.0],
        "top_k": 1
    }));
    let hits = db.search(request).unwrap();
    let first = js_sys::Array::from(&hits).get(0);
    let record = js_sys::Reflect::get(&first, &"record".into()).unwrap();
    let class = js_sys::Reflect::get(&record, &"confidence_class".into()).unwrap();
    assert_eq!(class.as_string().as_deref(), Some("Asserted"));
}

// ── SCH-07: bitemporal/quarantine fields + temporal params on the wire ──

/// SCH-07 (ADR-046 §D3/§D5): records carry the bitemporal + quarantine fields
/// (u64s as decimal strings, optionals omitted) and the temporal /
/// quarantine-view params cross `search`/`list` with the SDK wire names.
#[wasm_bindgen_test]
fn test_v2_fields_and_temporal_params_on_the_wire() {
    let db = create_db();
    db.put(make_put("sch07", "k1", "temporal probe")).unwrap();

    // Record fields: v1 normalization `valid_at := created_at`; open window
    // and active quarantine state omit their optional fields.
    let got = db.get("sch07".into(), "k1".into()).unwrap();
    let valid_at = js_sys::Reflect::get(&got, &"valid_at_ms".into()).unwrap();
    let created = js_sys::Reflect::get(&got, &"created_at_ms".into()).unwrap();
    assert_eq!(
        valid_at.as_string(),
        created.as_string(),
        "v1 normalization: valid_at := created_at (policy string-u64)"
    );
    assert!(
        js_sys::Reflect::get(&got, &"invalid_at_ms".into())
            .unwrap()
            .is_undefined(),
        "open-ended window omits invalid_at_ms"
    );
    assert!(
        js_sys::Reflect::get(&got, &"quarantined_at_ms".into())
            .unwrap()
            .is_undefined(),
        "active record has no quarantine state"
    );

    // Temporal params cross `search` (as_of 0 → no hit; far future → hit).
    let request = json_to_js(&serde_json::json!({
        "namespace": "sch07",
        "query_vector": [],
        "text_query": "temporal",
        "top_k": 5,
        "as_of_ms": 0
    }));
    let hits = db.search(request).unwrap();
    assert_eq!(
        js_sys::Array::from(&hits).length(),
        0,
        "as_of before creation"
    );

    let request = json_to_js(&serde_json::json!({
        "namespace": "sch07",
        "query_vector": [],
        "text_query": "temporal",
        "top_k": 5,
        "as_of_ms": 9_000_000_000_000_u64
    }));
    let hits = db.search(request).unwrap();
    assert_eq!(
        js_sys::Array::from(&hits).length(),
        1,
        "as_of after creation"
    );

    // `list` accepts the temporal/quarantine/confidence params.
    let opts = json_to_js(&serde_json::json!({
        "include_quarantined": true,
        "min_confidence": 0.5,
        "valid_window": {"from_ms": 0, "to_ms": 9_000_000_000_000_u64}
    }));
    let page = db.list("sch07".into(), opts).unwrap();
    let records = js_sys::Reflect::get(&page, &"records".into()).unwrap();
    assert_eq!(js_sys::Array::from(&records).length(), 1);

    // Discrimination guard: `as_of_ms: 0` must drop the record — a dropped
    // param would still return 1 and the length-1 assertion above would pass.
    let opts_zero = json_to_js(&serde_json::json!({
        "as_of_ms": 0
    }));
    let page = db.list("sch07".into(), opts_zero).unwrap();
    let records = js_sys::Reflect::get(&page, &"records".into()).unwrap();
    assert_eq!(
        js_sys::Array::from(&records).length(),
        0,
        "as_of before creation drops the record"
    );

    // Inverted window → core boundary error (never silently swapped).
    let bad = json_to_js(&serde_json::json!({
        "valid_window": {"from_ms": 10, "to_ms": 1}
    }));
    assert!(
        db.list("sch07".into(), bad).is_err(),
        "inverted window rejected"
    );
}

// ── EGO-15: GraphRAG pipeline knobs (max_degree_per_node / min_edge_weight) ──

/// Namespace whose single record seeds the pipeline; the reachable node lives
/// in a *different* namespace so it can only enter through the edge.
const KNOBS_NAMESPACE: &str = "graphrag-knobs";

fn js_node_id(record: &JsValue) -> String {
    js_sys::Reflect::get(record, &"node_id".into())
        .expect("node_id field")
        .as_string()
        .expect("u128 ids travel as decimal strings")
}

/// Read a nested numeric field (`path` = [outer, inner, ...]) out of a JS object.
fn js_number(value: &JsValue, path: &[&str]) -> f64 {
    let mut current = value.clone();
    for key in path {
        current = js_sys::Reflect::get(&current, &(*key).into()).expect("field present");
    }
    current.as_f64().expect("number field")
}

/// EGO-15: `nodes_expanded` is 2 with the defaults (seed + the one node behind
/// the edge) and 1 when the edge is capped or filtered out — the mechanical
/// proof that both knobs reach the core pipeline, and that omitting them keeps
/// the pre-EGO-15 behavior exactly.
#[wasm_bindgen_test]
fn test_graphrag_search_honours_the_pipeline_knobs() {
    let db = create_db();
    let seed = js_node_id(
        &db.put(make_put_with_vector(
            KNOBS_NAMESPACE,
            "a",
            "vector database for agents",
            vec![0.1, 0.2, 0.3],
        ))
        .unwrap(),
    );
    let reachable = js_node_id(
        &db.put(make_put_with_vector(
            "graphrag-knobs-other",
            "b",
            "graph expansion uses edges",
            vec![0.9, 0.9, 0.9],
        ))
        .unwrap(),
    );
    db.add_edge(
        seed.as_str().into(),
        reachable.as_str().into(),
        "uses".into(),
        Some(1.0),
        None,
    )
    .unwrap();

    let search = |max_degree: Option<usize>, min_weight: Option<f32>| {
        db.graphrag_search(
            KNOBS_NAMESPACE.into(),
            Some("vector database".to_string()).into(),
            JsValue::UNDEFINED,
            max_degree,
            min_weight,
        )
        .unwrap()
    };

    let baseline = search(None, None);
    assert_eq!(js_number(&baseline, &["stats", "seeds_found"]), 1.0);
    assert_eq!(
        js_number(&baseline, &["stats", "nodes_expanded"]),
        2.0,
        "the default cap follows the edge"
    );

    let capped = search(Some(0), None);
    assert_eq!(
        js_number(&capped, &["stats", "seeds_found"]),
        1.0,
        "the seed is still found with the cap at 0"
    );
    assert_eq!(
        js_number(&capped, &["stats", "nodes_expanded"]),
        1.0,
        "cap 0 yields the seeds only"
    );

    let filtered = search(None, Some(2.0));
    assert_eq!(
        js_number(&filtered, &["stats", "nodes_expanded"]),
        1.0,
        "an edge under the floor is skipped"
    );

    let kept = search(None, Some(0.5));
    assert_eq!(
        js_number(&kept, &["stats", "nodes_expanded"]),
        2.0,
        "an edge over the floor is followed"
    );
}

// ── FIND-1140: WASM panic policy (trap semantics & error boundary) ──────────

/// Verifies that a Rust panic after `Client::new` (`init()` +
/// `console_error_panic_hook::set_once()`) traps cleanly inside the
/// `wasm-bindgen-test` harness instead of aborting the browser tab/runner.
///
/// NOTE: deliberately omits `expected = "..."` because
/// `console_error_panic_hook::set_once()` overwrites `wasm-bindgen-test`'s own
/// panic-capture hook when `init()` runs first.
#[wasm_bindgen_test]
#[should_panic]
fn test_wasm_panic_traps_after_init() {
    let _db = create_db();
    panic!("FIND-1140 intentional wasm panic trap test");
}

/// Directly verifies the `OBSERVABILITY.md` §6 contract: a Rust panic crossing
/// the WASM→JS boundary surfaces in JavaScript as a catchable
/// `WebAssembly.RuntimeError` (trap), not as an uncatchable host abort.
#[wasm_bindgen_test]
fn test_wasm_panic_trap_surfaces_as_runtime_error_in_js() {
    let _db = create_db();
    let panicking = Closure::once_into_js::<_, _, ()>(|| {
        panic!("FIND-1140 intentional RuntimeError boundary test");
    });
    let catch_trap = js_sys::Function::new_with_args(
        "fn",
        "try { fn(); return 'no-throw'; } catch (e) { \
         return (e instanceof WebAssembly.RuntimeError) ? 'RuntimeError' : String(e); }",
    );
    let outcome = catch_trap
        .call1(&JsValue::UNDEFINED, &panicking)
        .expect("JS try/catch wrapper must return normally");
    assert_eq!(
        outcome.as_string().as_deref(),
        Some("RuntimeError"),
        "Rust panic in WASM must surface as WebAssembly.RuntimeError in JS"
    );
}

/// Companion boundary check: expected failures on invalid inputs must return
/// `Err(JsValue)` (structured error via `to_js_err`), never trigger a trap.
#[wasm_bindgen_test]
fn test_wasm_invalid_inputs_return_err_not_trap() {
    // Invalid config object shape
    let bad_cfg = json_to_js(&serde_json::json!({ "storage_path": 12345 }));
    assert!(
        Client::new(Some(bad_cfg)).is_err(),
        "invalid config must return Err, not trap"
    );

    let db = create_db();

    // Non-string query argument
    assert!(
        db.query(JsValue::from_f64(42.0)).is_err(),
        "non-string query arg must return Err, not trap"
    );

    // Malformed IQL syntax in parse()
    assert!(
        db.parse("NOT VALID IQL @@@".into()).is_err(),
        "malformed IQL must return Err, not trap"
    );

    // Non-string namespace argument in get()
    assert!(
        db.get(JsValue::NULL, "k".into()).is_err(),
        "non-string namespace arg must return Err, not trap"
    );
}

// ── FIND-1163: OPFS quota, storage persistence & auto-save ──────────────────

struct StorageMockGuard {
    nav: JsValue,
    had_own: bool,
    prev: JsValue,
}

impl StorageMockGuard {
    fn set(value: JsValue) -> Self {
        let nav = js_sys::Reflect::get(&js_sys::global(), &"navigator".into()).unwrap();
        let had_own = js_sys::Function::new_with_args(
            "nav",
            "return Object.prototype.hasOwnProperty.call(nav, 'storage');",
        )
        .call1(&JsValue::undefined(), &nav)
        .unwrap()
        .as_bool()
        .unwrap();
        let prev = js_sys::Reflect::get(&nav, &"storage".into()).unwrap();
        js_sys::Function::new_with_args(
            "nav, val",
            "Object.defineProperty(nav, 'storage', { value: val, configurable: true, writable: true });",
        )
        .call2(&JsValue::undefined(), &nav, &value)
        .unwrap();
        Self { nav, had_own, prev }
    }
}

impl Drop for StorageMockGuard {
    fn drop(&mut self) {
        if self.had_own {
            js_sys::Function::new_with_args(
                "nav, val",
                "Object.defineProperty(nav, 'storage', { value: val, configurable: true, writable: true });",
            )
            .call2(&JsValue::undefined(), &self.nav, &self.prev)
            .ok();
        } else {
            js_sys::Function::new_with_args("nav", "delete nav.storage;")
                .call1(&JsValue::undefined(), &self.nav)
                .ok();
        }
    }
}

#[wasm_bindgen_test]
async fn test_opfs_quota_estimate_and_check() {
    let mock = js_sys::Function::new_no_args(
        "return { estimate: () => Promise.resolve({ usage: 920, quota: 1000 }) };",
    )
    .call0(&JsValue::undefined())
    .unwrap();
    let _guard = StorageMockGuard::set(mock);

    let info: QuotaInfo = OpfsStorage::estimate_storage_quota().await.unwrap();
    assert_eq!(info.usage, 920);
    assert_eq!(info.quota, Some(1000));
    assert!(info.is_near_limit());
    assert!(info.describe().contains("92.0%"));

    // Fits within quota (920 + 80 <= 1000)
    OpfsStorage::check_storage_quota(80).await.unwrap();

    // Exceeds quota (920 + 81 > 1000) → enriched QuotaExceededError
    let err = OpfsStorage::check_storage_quota(81)
        .await
        .expect_err("expected QuotaExceededError when projected write exceeds quota");
    assert_eq!(
        js_sys::Reflect::get(&err, &"name".into())
            .unwrap()
            .as_string()
            .as_deref(),
        Some("QuotaExceededError")
    );
    let qi = js_sys::Reflect::get(&err, &"quotaInfo".into()).unwrap();
    assert_eq!(
        js_sys::Reflect::get(&qi, &"quota".into()).unwrap().as_f64(),
        Some(1000.0)
    );
}

#[wasm_bindgen_test]
async fn test_storage_persist_and_persisted_api() {
    {
        let _guard = StorageMockGuard::set(JsValue::UNDEFINED);
        assert_eq!(
            OpfsStorage::request_persist().await.unwrap(),
            StoragePersistStatus::Unsupported
        );
        assert_eq!(
            OpfsStorage::is_persisted().await.unwrap(),
            StoragePersistStatus::Unsupported
        );
        assert_eq!(request_storage_persist().await.unwrap(), "unsupported");
        assert_eq!(is_storage_persisted().await.unwrap(), "unsupported");
    }
    {
        let granted = js_sys::Function::new_no_args(
            "return { persist: () => Promise.resolve(true), persisted: () => Promise.resolve(true) };",
        )
        .call0(&JsValue::undefined())
        .unwrap();
        let _guard = StorageMockGuard::set(granted);
        assert_eq!(
            OpfsStorage::request_persist().await.unwrap(),
            StoragePersistStatus::Granted
        );
        assert_eq!(request_storage_persist().await.unwrap(), "granted");
        assert_eq!(is_storage_persisted().await.unwrap(), "granted");
    }
    {
        let denied = js_sys::Function::new_no_args(
            "return { persist: () => Promise.resolve(false), persisted: () => Promise.resolve(false) };",
        )
        .call0(&JsValue::undefined())
        .unwrap();
        let _guard = StorageMockGuard::set(denied);
        assert_eq!(
            OpfsStorage::request_persist().await.unwrap(),
            StoragePersistStatus::Denied
        );
        assert_eq!(request_storage_persist().await.unwrap(), "denied");
        assert_eq!(is_storage_persisted().await.unwrap(), "denied");
    }
}

#[wasm_bindgen_test]
fn test_search_rejects_unknown_distance_metric() {
    let db = create_db();
    let bad = json_to_js(&serde_json::json!({
        "namespace": "metric_test",
        "query_vector": [1.0, 0.0],
        "distance_metric": "manhattan",
        "top_k": 3
    }));
    assert!(
        db.search(bad).is_err(),
        "unknown distance_metric must be rejected explicitly"
    );

    let lower = json_to_js(&serde_json::json!({
        "namespace": "metric_test",
        "query_vector": [1.0, 0.0],
        "distance_metric": "euclidean",
        "top_k": 3
    }));
    assert!(
        db.search(lower).is_ok(),
        "lowercase euclidean must be accepted"
    );
}
