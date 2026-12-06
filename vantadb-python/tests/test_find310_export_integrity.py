"""FIND-310: ``verify_export_integrity`` on the Python SDK surface (MEMG-15).

The Rust SDK exposes the export integrity verification; before FIND-310 the
Python binding did not, so a Python user could write an export + manifest but
could not verify it without dropping to Rust.
"""

from __future__ import annotations

import pathlib

import pytest
from vantadb_py import Client, StorageError


@pytest.fixture()
def db():
    client = Client(":memory:", backend="memory")
    client.put("agent/main", "task-1", "alpha")
    client.put("agent/main", "task-2", "beta")
    yield client


def test_verify_export_integrity_reports_ok(db, tmp_path: pathlib.Path):
    path = tmp_path / "export.jsonl"
    report = db.export_all(str(path))
    assert path.exists()
    assert pathlib.Path(report["manifest_path"]).exists()

    verification = db.verify_export_integrity(str(path))
    assert verification["status"] == "ok"
    assert verification["expected_sha256"] == verification["actual_sha256"]
    assert verification["expected_sha256"] == report["sha256"]
    assert verification["records"] == report["records_exported"]
    assert verification["namespaces"] == ["agent/main"]
    # Integrity, not authenticity — the declared boundary travels with the result.
    assert verification["limits"]


def test_verify_export_integrity_detects_tampering(db, tmp_path: pathlib.Path):
    path = tmp_path / "export.jsonl"
    db.export_all(str(path))
    with open(path, "a", encoding="utf-8") as fh:
        fh.write('{"namespace":"agent/main","key":"injected","payload":"x"}\n')

    verification = db.verify_export_integrity(str(path))
    assert verification["status"] == "mismatch"
    assert verification["expected_sha256"] != verification["actual_sha256"]


def test_verify_export_integrity_without_manifest_is_never_ok(
    db, tmp_path: pathlib.Path
):
    path = tmp_path / "export.jsonl"
    report = db.export_all(str(path))
    pathlib.Path(report["manifest_path"]).unlink()

    verification = db.verify_export_integrity(str(path))
    assert verification["status"] == "no_manifest"
    assert verification["expected_sha256"] is None
    assert verification["records"] == 0


def test_verify_export_integrity_missing_file_raises(db, tmp_path: pathlib.Path):
    # B017: se asserta el tipo concreto que el binding produce (medido: StorageError),
    # no Exception, para que un cambio de jerarquia rompa el test en vez de pasar.
    with pytest.raises(StorageError):
        db.verify_export_integrity(str(tmp_path / "does-not-exist.jsonl"))
