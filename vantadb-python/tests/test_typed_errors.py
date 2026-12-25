"""MOD-20: typed Error hierarchy + structured query results.

The binding exposes a `Error` hierarchy (inheriting from `RuntimeError`
so `except RuntimeError` keeps working) mapping the core `Error` variants
to specific subclasses, plus `query_structured()` which returns a structured
dict instead of the formatted string of `query()`.
"""

import os
import shutil

import pytest
import vantadb_py as vanta

TEST_DB_PATH = "./test_typed_errors_db"


@pytest.fixture(autouse=True)
def cleanup():
    def _clean():
        for path in glob_like():
            if os.path.exists(path):
                shutil.rmtree(path, ignore_errors=True)

    yield
    _clean()


def glob_like():
    import glob

    return glob.glob(f"{TEST_DB_PATH}_*")


def _db():
    return vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)


def _unique_path():
    import uuid

    return f"{TEST_DB_PATH}_{uuid.uuid4().hex[:8]}"


# ── Hierarchy shape ──────────────────────────────────────────────────────────


def test_hierarchy_base_is_runtimeerror_and_exception():
    """Error must be catchable as RuntimeError and Exception (backward compat)."""
    assert issubclass(vanta.Error, RuntimeError)
    assert issubclass(vanta.Error, Exception)
    for name in (
        "NotFoundError",
        "ValidationError",
        "CorruptError",
        "StorageError",
        "ConflictError",
        "UnsupportedError",
        "ResourceLimitError",
        "BusyError",
        "NoVectorError",
        "TimeoutError",
    ):
        cls = getattr(vanta, name)
        assert issubclass(cls, vanta.Error), f"{name} must subclass Error"


# ── Typed error mapping ──────────────────────────────────────────────────────


def test_supersede_missing_key_raises_not_found():
    """Missing keys on supersede map to NotFoundError (and are Error/RuntimeError)."""
    db = _db()
    try:
        db.put("ns", "k", "payload")
        with pytest.raises(vanta.NotFoundError) as exc:
            db.supersede("ns", "ghost", "k")
        assert isinstance(exc.value, vanta.Error)
        assert isinstance(exc.value, RuntimeError)
    finally:
        db.close()


# ── ERR-PY-01: canonical code / retriable / hint metadata ───────────────────


def test_not_found_carries_canonical_code_and_meta():
    """ERR-PY-01: raised errors expose code/retriable/hint attributes with the
    exact canonical `VANTADB_*` wire value (spec docs/api/ERROR_HANDLING.md §1.1)."""
    db = _db()
    try:
        db.put("ns", "k", "payload")
        with pytest.raises(vanta.NotFoundError) as exc:
            db.supersede("ns", "ghost", "k")
        assert exc.value.code == "VANTADB_NOT_FOUND"
        assert exc.value.retriable is False
        assert isinstance(exc.value.hint, str) and exc.value.hint
        # code must also survive the base-class catch path
        assert exc.value.args  # message preserved
    finally:
        db.close()


def test_validation_error_carries_canonical_code():
    """ValidationError maps to VANTADB_VALIDATION_ERROR, non-retriable."""
    db = _db()
    try:
        db.put("ns", "k", "payload")
        with pytest.raises(vanta.ValidationError) as exc:
            db.supersede("ns", "k", "k")
        assert exc.value.code == "VANTADB_VALIDATION_ERROR"
        assert exc.value.retriable is False
    finally:
        db.close()


def test_wal_error_maps_to_storage_error_with_io_code():
    """FIND-1138: Core Error::Wal maps to StorageError (not CorruptError) with
    canonical .code == VANTADB_IO_ERROR and .retriable == True."""
    from pathlib import Path

    path = _unique_path()
    db = vanta.Client(path, memory_limit_bytes=128 * 1024 * 1024)
    try:
        db.put("ns", "k", "payload")
        db.flush()
    finally:
        db.close()

    wal_files = sorted(
        p for p in Path(path).rglob("*.wal") if p.is_file() and p.stat().st_size >= 20
    )
    assert wal_files, f"expected at least one WAL file with header under {path}"
    target = wal_files[0]
    raw = bytearray(target.read_bytes())
    # Bytes 16..20 hold the WalHeader CRC; flipping byte 16 keeps magic/version
    # intact so WalHeader::deserialize returns Error::Wal (CRC mismatch).
    raw[16] ^= 0xFF
    target.write_bytes(raw)

    with pytest.raises(vanta.StorageError) as exc:
        vanta.Client(path, memory_limit_bytes=128 * 1024 * 1024)
    assert not isinstance(exc.value, vanta.CorruptError)
    assert isinstance(exc.value, vanta.Error)
    assert isinstance(exc.value, RuntimeError)
    assert exc.value.code == "VANTADB_IO_ERROR"
    assert exc.value.retriable is True
    assert isinstance(exc.value.hint, str) and exc.value.hint
    d = vanta.error_to_dict(exc.value)
    assert d["name"] == "StorageError"
    assert d["code"] == "VANTADB_IO_ERROR"
    assert d["retriable"] is True
    assert d["hint"] == exc.value.hint


def test_error_to_dict_plain_shape():
    """vanta.error_to_dict mirrors the TS toJSON() shape (create_exception
    types cannot carry methods, so the plain-dict helper is the contract)."""
    db = _db()
    try:
        db.put("ns", "k", "payload")
        with pytest.raises(vanta.Error) as exc:
            db.supersede("ns", "ghost", "k")
        d = vanta.error_to_dict(exc.value)
        assert d["name"] == "NotFoundError"
        assert d["code"] == "VANTADB_NOT_FOUND"
        assert d["retriable"] is False
        assert isinstance(d["message"], str) and d["message"]
        assert isinstance(d["hint"], str) and d["hint"]
    finally:
        db.close()


def test_supersede_same_key_raises_validation():
    """old == new on supersede maps to ValidationError."""
    db = _db()
    try:
        db.put("ns", "k", "payload")
        with pytest.raises(vanta.ValidationError):
            db.supersede("ns", "k", "k")
    finally:
        db.close()


def test_catch_all_vanta_error_catches_all():
    """A single `except Error` should catch both mapped families."""
    db = _db()
    try:
        db.put("ns", "k", "payload")
        for trigger in ("missing", "same"):
            try:
                if trigger == "missing":
                    db.supersede("ns", "ghost", "k")
                else:
                    db.supersede("ns", "k", "k")
                assert False, f"{trigger} should have raised"
            except vanta.Error:
                pass  # expected — both families are Error
    finally:
        db.close()


def test_legacy_runtimeerror_except_still_works():
    """Old `except RuntimeError` callers still catch VantaDB errors."""
    db = _db()
    try:
        db.put("ns", "k", "payload")
        try:
            db.supersede("ns", "ghost", "k")
            assert False, "should have raised"
        except RuntimeError:
            pass  # backward compat preserved
    finally:
        db.close()


# ── query_structured() ───────────────────────────────────────────────────────


def test_query_structured_write_and_read():
    """query_structured returns a dict with a `kind` discriminator."""
    db = _db()
    try:
        write = db.query_structured('INSERT NODE#42 TYPE Person { name: "queryable" }')
        assert isinstance(write, dict)
        assert write["kind"] == "write"
        assert write["affected_nodes"] >= 1
        assert isinstance(write["node_id"], str)

        result = db.query_structured("FROM Person")
        assert isinstance(result, dict)
        assert result["kind"] == "read"
        assert isinstance(result["nodes"], list)
        ids = [n["id"] for n in result["nodes"]]
        assert "42" in ids, f"query result should include node 42, got {ids}"
    finally:
        db.close()


def test_query_still_returns_string():
    """The legacy query() is unchanged — additive, not breaking."""
    db = _db()
    try:
        write = db.query('INSERT NODE#42 TYPE Person { name: "q" }')
        assert isinstance(write, str)
        result = db.query("FROM Person")
        assert isinstance(result, str)
        assert "42" in result
    finally:
        db.close()
