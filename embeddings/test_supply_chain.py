#!/usr/bin/env python3
"""
Offline supply-chain security tests for embeddings/{verify.py,download.py,manifest.json,manifest.lock}.
FIND-641 / T55: verify 100% fail-closed behavior with temporary fixtures (no network).
"""
from __future__ import annotations

import hashlib
import json
import os
import pathlib
import sys
from types import SimpleNamespace

import pytest

HERE = pathlib.Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import download  # noqa: E402
import verify  # noqa: E402


def _sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _minimal_manifest(models: list[dict], default: str = "m1") -> dict:
    return {"version": 1, "default": default, "models": models}


def _sample_models() -> list[dict]:
    models = []
    # Keep 3 en, 3 es, 3 combined + qwen3 exception to satisfy check_structure baseline
    specs = [
        ("m-en-1", "org/m-en-1", "1111111", 384, "en", "onnx/model.onnx"),
        ("m-en-2", "org/m-en-2", "2222222", 384, "en", "onnx/model.onnx"),
        ("m-en-3", "org/m-en-3", "3333333", 768, "en", "onnx/model.onnx"),
        ("m-es-1", "org/m-es-1", "4444444", 768, "es", "onnx/model.onnx"),
        ("m-es-2", "org/m-es-2", "5555555", 384, "es", "onnx/model.onnx"),
        ("m-es-3", "org/m-es-3", "6666666", 512, "es", "onnx/model.onnx"),
        ("m-co-1", "org/m-co-1", "7777777", 384, "combined", "onnx/model.onnx"),
        ("m-co-2", "org/m-co-2", "8888888", 1024, "combined", "onnx/model.onnx"),
        ("m-co-3", "org/m-co-3", "9999999", 768, "combined", "onnx/model.onnx"),
    ]
    for mid, repo, rev, dim, grp, onnx in specs:
        models.append(
            {
                "id": mid,
                "repo": repo,
                "rev": rev,
                "dim": dim,
                "size_onnx_mb": 100,
                "size_hf_mb": 100,
                "onnx": onnx,
                "langs": ["en"],
                "license": "MIT",
                "group": grp,
            }
        )
    models.append(
        {
            "id": "qwen3-embedding-8b",
            "repo": "Qwen/Qwen3-Embedding-8B",
            "rev": "1d8ad4c",
            "dim": 4096,
            "size_onnx_mb": None,
            "size_hf_mb": 16000,
            "onnx": None,
            "langs": ["en"],
            "license": "Apache-2.0",
            "group": "combined",
            "exception": ">3GB",
        }
    )
    return models


def _lock_for_models(models: list[dict], onnx_hash: str, tok_hash: str) -> dict:
    return {
        "version": 1,
        "models": [
            {
                "id": m["id"],
                "repo": m["repo"],
                "rev": m["rev"],
                "sha256": {
                    m["onnx"]: onnx_hash,
                    "tokenizer.json": tok_hash,
                },
            }
            for m in models
            if m.get("onnx") is not None
        ],
    }


def test_repo_manifest_and_lock_completeness() -> None:
    raw_manifest = (HERE / "manifest.json").read_text(encoding="utf-8")
    assert raw_manifest.endswith("\n"), "manifest.json must end with trailing newline"
    manifest = json.loads(raw_manifest)
    lock = json.loads((HERE / "manifest.lock").read_text(encoding="utf-8"))

    onnx_models = [m for m in manifest["models"] if m.get("onnx") is not None]
    assert len(onnx_models) == 9
    lock_by_id = {e["id"]: e for e in lock["models"]}
    assert set(lock_by_id.keys()) == {m["id"] for m in onnx_models}
    for m in onnx_models:
        entry = lock_by_id[m["id"]]
        assert entry["repo"] == m["repo"]
        assert entry["rev"] == m["rev"]
        assert m["onnx"] in entry["sha256"]
        assert "tokenizer.json" in entry["sha256"]


def test_verify_load_lock_rejects_missing_and_corrupt_json(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    missing_lock = tmp_path / "missing.lock"
    monkeypatch.setattr(verify, "LOCK", missing_lock)
    monkeypatch.setattr(verify, "_lock_cache", None)
    with pytest.raises(FileNotFoundError):
        verify.load_lock()

    corrupt_lock = tmp_path / "corrupt.lock"
    corrupt_lock.write_text("{not valid json", encoding="utf-8")
    monkeypatch.setattr(verify, "LOCK", corrupt_lock)
    monkeypatch.setattr(verify, "_lock_cache", None)
    with pytest.raises(ValueError):
        verify.load_lock()


def test_verify_locked_hashes_rejects_missing_lock_entry(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    lock_file = tmp_path / "manifest.lock"
    lock_file.write_text(json.dumps({"version": 1, "models": []}), encoding="utf-8")
    monkeypatch.setattr(verify, "LOCK", lock_file)
    monkeypatch.setattr(verify, "_lock_cache", None)

    model_dir = tmp_path / "models" / "unlisted-model"
    model_dir.mkdir(parents=True)
    (model_dir / "onnx").mkdir()
    (model_dir / "onnx" / "model.onnx").write_bytes(b"fake-onnx")
    (model_dir / "tokenizer.json").write_bytes(b"{}")

    assert verify.verify_locked_hashes("unlisted-model", model_dir) is False


def test_verify_locked_hashes_rejects_missing_file_and_hash_mismatch(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    onnx_bytes = b"valid-onnx-weights"
    tok_bytes = b'{"version":"1.0"}'
    lock_file = tmp_path / "manifest.lock"
    lock_file.write_text(
        json.dumps(
            {
                "version": 1,
                "models": [
                    {
                        "id": "m1",
                        "repo": "org/m1",
                        "rev": "1234567",
                        "sha256": {
                            "onnx/model.onnx": _sha256_bytes(onnx_bytes),
                            "tokenizer.json": _sha256_bytes(tok_bytes),
                        },
                    }
                ],
            }
        ),
        encoding="utf-8",
    )
    monkeypatch.setattr(verify, "LOCK", lock_file)
    monkeypatch.setattr(verify, "_lock_cache", None)

    model_dir = tmp_path / "models" / "m1"
    (model_dir / "onnx").mkdir(parents=True)
    (model_dir / "onnx" / "model.onnx").write_bytes(onnx_bytes)
    # tokenizer.json missing -> fail-closed
    assert verify.verify_locked_hashes("m1", model_dir) is False

    # Now add tampered tokenizer.json -> fail-closed
    (model_dir / "tokenizer.json").write_bytes(b'{"tampered":true}')
    assert verify.verify_locked_hashes("m1", model_dir) is False

    # Restore valid tokenizer.json -> passes
    (model_dir / "tokenizer.json").write_bytes(tok_bytes)
    assert verify.verify_locked_hashes("m1", model_dir) is True


def test_verify_model_does_not_fallback_to_arbitrary_rglob_onnx(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    onnx_bytes = b"expected-onnx"
    tok_bytes = b"{}"
    lock_file = tmp_path / "manifest.lock"
    lock_file.write_text(
        json.dumps(
            {
                "version": 1,
                "models": [
                    {
                        "id": "m1",
                        "repo": "org/m1",
                        "rev": "1234567",
                        "sha256": {
                            "onnx/model.onnx": _sha256_bytes(onnx_bytes),
                            "tokenizer.json": _sha256_bytes(tok_bytes),
                        },
                    }
                ],
            }
        ),
        encoding="utf-8",
    )
    models_dir = tmp_path / "models"
    model_dir = models_dir / "m1"
    model_dir.mkdir(parents=True)
    # Put an arbitrary unpinned .onnx instead of onnx/model.onnx
    (model_dir / "evil.onnx").write_bytes(b"evil")
    (model_dir / "tokenizer.json").write_bytes(tok_bytes)

    monkeypatch.setattr(verify, "LOCK", lock_file)
    monkeypatch.setattr(verify, "MODELS_DIR", models_dir)
    monkeypatch.setattr(verify, "_lock_cache", None)

    ort_called = False

    def fake_inference_session(*_a, **_kw):
        nonlocal ort_called
        ort_called = True
        raise AssertionError("InferenceSession must not be invoked on unverified/missing ONNX")

    monkeypatch.setitem(sys.modules, "onnxruntime", SimpleNamespace(InferenceSession=fake_inference_session))
    monkeypatch.setitem(sys.modules, "tokenizers", SimpleNamespace(Tokenizer=SimpleNamespace(from_file=lambda p: None)))

    m = {
        "id": "m1",
        "repo": "org/m1",
        "rev": "1234567",
        "dim": 384,
        "onnx": "onnx/model.onnx",
        "group": "en",
    }
    assert verify.verify_model(m) is False
    assert ort_called is False


def test_verify_check_structure_validates_parity_and_completeness(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    models = _sample_models()
    manifest = _minimal_manifest(models, default="m-co-1")
    h1 = _sha256_bytes(b"onnx")
    h2 = _sha256_bytes(b"tok")
    lock = _lock_for_models(models, h1, h2)

    lock_file = tmp_path / "manifest.lock"
    models_dir = tmp_path / "models"
    monkeypatch.setattr(verify, "LOCK", lock_file)
    monkeypatch.setattr(verify, "MODELS_DIR", models_dir)

    # 1. Valid 9/9 lock passes
    lock_file.write_text(json.dumps(lock), encoding="utf-8")
    monkeypatch.setattr(verify, "_lock_cache", None)
    assert verify.check_structure(manifest) is True

    # 2. Missing one ONNX model from lock -> fails
    incomplete = {"version": 1, "models": lock["models"][:-1]}
    lock_file.write_text(json.dumps(incomplete), encoding="utf-8")
    monkeypatch.setattr(verify, "_lock_cache", None)
    assert verify.check_structure(manifest) is False

    # 3. Rev mismatch -> fails
    drifted = json.loads(json.dumps(lock))
    drifted["models"][0]["rev"] = "0000000"
    lock_file.write_text(json.dumps(drifted), encoding="utf-8")
    monkeypatch.setattr(verify, "_lock_cache", None)
    assert verify.check_structure(manifest) is False


def _model_dir_with_entry(tmp_path: pathlib.Path, tamper_tok: bool = False) -> tuple[pathlib.Path, dict, dict]:
    """Fixture minimo: modelo en disco con tokenizer valido + entrada de lock que lo pina."""
    good_tok = b'{"version":"1.0"}'
    model_dir = tmp_path / "models" / "m1"
    (model_dir / "onnx").mkdir(parents=True)
    (model_dir / "tokenizer.json").write_bytes(b'{"tampered":true}' if tamper_tok else good_tok)
    m = {"id": "m1", "repo": "org/m1", "rev": "1234567", "onnx": None}
    entry = {
        "id": "m1",
        "repo": "org/m1",
        "rev": "1234567",
        "sha256": {"tokenizer.json": _sha256_bytes(good_tok)},
    }
    return model_dir, m, entry


def _escape_decoys(tmp_path: pathlib.Path) -> list[pathlib.Path]:
    """Ficheros del usuario fuera de models/m1 que el PoC de FIND-505 borraba."""
    outside_model = tmp_path / "models" / "escape.txt"
    outside_all = tmp_path / "escape.txt"
    outside_model.parent.mkdir(parents=True, exist_ok=True)
    outside_model.write_bytes(b"user data")
    outside_all.write_bytes(b"user data")
    return [outside_model, outside_all]


# FIND-1002 / FIND-505 H1: `rel` sale del manifest.lock (dato no confiable) y
# `local_dir / rel` + `unlink()` era borrado arbitrario de ficheros del usuario.
@pytest.mark.parametrize(
    "evil_rel",
    ["../escape.txt", "a/../../escape.txt", r"..\escape.txt", "../../escape.txt"],
)
def test_verify_dir_against_lock_rejects_relative_escape(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, evil_rel: str
) -> None:
    decoys = _escape_decoys(tmp_path)
    model_dir, m, entry = _model_dir_with_entry(tmp_path)
    entry["sha256"][evil_rel] = "0" * 64  # hash elegido por el atacante -> mismatch garantizado

    assert download.verify_dir_against_lock(m, model_dir, entry) is False
    for decoy in decoys:
        assert decoy.exists(), f"{evil_rel!r} escapo de local_dir y borro {decoy}"


def test_verify_dir_against_lock_rejects_absolute_and_unc_paths(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    decoy = tmp_path / "escape.txt"
    decoy.write_bytes(b"user data")
    model_dir, m, entry = _model_dir_with_entry(tmp_path)
    entry["sha256"][str(decoy)] = "0" * 64

    assert download.verify_dir_against_lock(m, model_dir, entry) is False
    assert decoy.exists(), "una ruta absoluta en el lock borro el fichero senuelo"
    err = capsys.readouterr().err
    assert str(decoy) in err, f"el error debe nombrar la ruta resuelta: {err!r}"
    assert str(model_dir.resolve()) in err, f"el error debe nombrar local_dir: {err!r}"

    # Literal del contrato (FIND-1002): ruta absoluta de Windows tal cual.
    entry["sha256"] = {"C:/tmp/x": "0" * 64}
    assert download.verify_dir_against_lock(m, model_dir, entry) is False


def test_verify_dir_against_lock_does_not_unlink_onnx_outside_dir(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    model_dir, m, entry = _model_dir_with_entry(tmp_path, tamper_tok=True)
    decoy = tmp_path / "models" / "onnx_decoy.bin"
    decoy.write_bytes(b"user data")
    m["onnx"] = "../onnx_decoy.bin"  # tambien borrado por :181-182 en el PoC
    entry["sha256"][m["onnx"]] = "0" * 64  # el atacante controla el hash -> mismatch garantizado

    assert download.verify_dir_against_lock(m, model_dir, entry) is False
    assert decoy.exists(), "m['onnx'] fuera de local_dir borro el fichero senuelo"


def test_verify_dir_against_lock_accepts_legit_nested_relative_path(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    onnx_bytes = b"legit-onnx"
    model_dir, m, entry = _model_dir_with_entry(tmp_path)
    (model_dir / "onnx" / "model.onnx").write_bytes(onnx_bytes)
    entry["sha256"]["onnx/model.onnx"] = _sha256_bytes(onnx_bytes)

    assert download.verify_dir_against_lock(m, model_dir, entry) is True


def test_verify_dir_against_lock_rejects_symlink_escape(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    decoy = tmp_path / "escape.txt"
    decoy.write_bytes(b"user data")
    model_dir, m, entry = _model_dir_with_entry(tmp_path)
    link = model_dir / "sub"
    try:
        link.symlink_to(tmp_path, target_is_directory=True)
    except (OSError, NotImplementedError):
        pytest.skip("symlinks no disponibles en este host")
    entry["sha256"]["sub/escape.txt"] = "0" * 64

    assert download.verify_dir_against_lock(m, model_dir, entry) is False
    assert decoy.exists(), "un symlink de directorio dentro de local_dir permitio borrar fuera"


def test_verify_dir_against_lock_fails_cleanly_on_non_file_entries(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Entrada vacia, "." o un directorio: FAIL limpio, nunca traceback de sha256_file."""
    model_dir, m, entry = _model_dir_with_entry(tmp_path)
    for degenerate in ("", ".", "onnx"):
        lock_entry = dict(entry, sha256={"tokenizer.json": entry["sha256"]["tokenizer.json"], degenerate: "0" * 64})
        assert download.verify_dir_against_lock(m, model_dir, lock_entry) is False


# FIND-1005 (deuda A1 de FIND-1002): `verify.py:92` usaba `model_dir / rel` con
# `rel` del manifest.lock sin contencion. No borra, pero hashea y reporta rutas
# que escapan del dir del modelo: oraculo de lectura sobre el filesystem. El
# detector es el espia de `sha256_file` (leer == hashear): el fichero senuelo
# jamas puede aparecer en la lista de rutas hasheadas.
def _verify_lock_for(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, sha: dict[str, str], mid: str = "m1"
) -> pathlib.Path:
    """Lock temporal con un modelo + su dir en disco (sin ficheros: los pone el test)."""
    lock_file = tmp_path / "manifest.lock"
    lock_file.write_text(
        json.dumps({"version": 1, "models": [{"id": mid, "repo": "org/m1", "rev": "1234567", "sha256": sha}]}),
        encoding="utf-8",
    )
    monkeypatch.setattr(verify, "LOCK", lock_file)
    monkeypatch.setattr(verify, "_lock_cache", None)
    model_dir = tmp_path / "models" / mid
    model_dir.mkdir(parents=True, exist_ok=True)
    return model_dir


def _spy_sha256(monkeypatch: pytest.MonkeyPatch) -> list[pathlib.Path]:
    """Rutas que verify.py realmente hasheo (es decir, leyo)."""
    seen: list[pathlib.Path] = []
    real = verify.sha256_file

    def spy(path):
        seen.append(pathlib.Path(path).resolve())
        return real(path)

    monkeypatch.setattr(verify, "sha256_file", spy)
    return seen


@pytest.mark.parametrize(
    "evil_rel",
    ["../escape.txt", "a/../../escape.txt", r"..\escape.txt", "../../escape.txt"],
)
def test_verify_locked_hashes_rejects_relative_escape(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, evil_rel: str
) -> None:
    decoys = _escape_decoys(tmp_path)  # models/escape.txt y escape.txt: uno por profundidad
    seen = _spy_sha256(monkeypatch)
    model_dir = _verify_lock_for(tmp_path, monkeypatch, {evil_rel: "0" * 64})

    assert verify.verify_locked_hashes("m1", model_dir) is False
    for decoy in decoys:
        assert decoy.exists(), "verify.py no borra: los senuelos deben seguir ahi"
        assert decoy.resolve() not in seen, f"{evil_rel!r} hizo hashear un fichero fuera del modelo (oraculo)"


def test_verify_locked_hashes_rejects_absolute_and_unc_paths(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    decoy = tmp_path / "escape.txt"
    decoy.write_bytes(b"user data")
    seen = _spy_sha256(monkeypatch)
    model_dir = _verify_lock_for(tmp_path, monkeypatch, {str(decoy): "0" * 64})
    assert verify.verify_locked_hashes("m1", model_dir) is False
    assert decoy.resolve() not in seen, "una ruta absoluta real hizo hashear el fichero senuelo"

    # UNC y absoluta inexistente: rechazo por contencion (mensaje accionable), no "faltante".
    for evil_abs in ("//server/share/x", r"\\server\share\x", "C:/tmp/x"):
        capsys.readouterr()
        md = _verify_lock_for(tmp_path, monkeypatch, {evil_abs: "0" * 64})
        assert verify.verify_locked_hashes("m1", md) is False
        out = capsys.readouterr().out
        assert "fuera de" in out, f"{evil_abs!r} no se rechazo por contencion: {out!r}"


def test_verify_locked_hashes_rejects_symlink_escape(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    decoy = tmp_path / "escape.txt"
    decoy.write_bytes(b"user data")
    seen = _spy_sha256(monkeypatch)
    model_dir = _verify_lock_for(tmp_path, monkeypatch, {"sub/escape.txt": "0" * 64})
    try:
        (model_dir / "sub").symlink_to(tmp_path, target_is_directory=True)
    except (OSError, NotImplementedError):
        pytest.skip("symlinks no disponibles en este host")

    assert verify.verify_locked_hashes("m1", model_dir) is False
    assert decoy.resolve() not in seen, "un symlink de directorio dentro del modelo permitio leer fuera"


def test_verify_locked_hashes_fails_cleanly_on_non_file_entries(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """`""`, `"."` y un directorio resuelven a model_dir: FAIL limpio, nunca traceback."""
    for degenerate in ("", ".", "onnx"):
        model_dir = _verify_lock_for(tmp_path, monkeypatch, {degenerate: "0" * 64})
        (model_dir / "onnx").mkdir(exist_ok=True)
        assert verify.verify_locked_hashes("m1", model_dir) is False


# FIND-1005 (extendido al resto del archivo): `verify_model` abria
# `model_dir / m["onnx"]` (campo del manifest) y `model_dir = MODELS_DIR / mid`
# sin contencion. Con un lock sin la clave onnx, `verify_locked_hashes` pasaba y
# se abria un ONNX de fuera del dir del modelo (onnxruntime parsea el fichero).
def test_verify_model_rejects_onnx_outside_model_dir(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tok_bytes = b"{}"
    evil_onnx = tmp_path / "evil.onnx"
    evil_onnx.write_bytes(b"evil")
    models_dir = tmp_path / "models"
    model_dir = models_dir / "m1"
    model_dir.mkdir(parents=True)
    (model_dir / "tokenizer.json").write_bytes(tok_bytes)
    # Lock SIN la clave onnx: verify_locked_hashes no la exige, solo verifica lo que pina.
    lock_file = tmp_path / "manifest.lock"
    lock_file.write_text(
        json.dumps(
            {"version": 1, "models": [{"id": "m1", "repo": "org/m1", "rev": "1234567", "sha256": {"tokenizer.json": _sha256_bytes(tok_bytes)}}]}
        ),
        encoding="utf-8",
    )
    monkeypatch.setattr(verify, "LOCK", lock_file)
    monkeypatch.setattr(verify, "MODELS_DIR", models_dir)
    monkeypatch.setattr(verify, "_lock_cache", None)

    opened: list[str] = []

    def fake_session(path, **_kw):
        opened.append(path)
        return object()

    monkeypatch.setitem(sys.modules, "onnxruntime", SimpleNamespace(InferenceSession=fake_session))
    monkeypatch.setitem(sys.modules, "tokenizers", SimpleNamespace(Tokenizer=SimpleNamespace(from_file=lambda p: None)))

    m = {"id": "m1", "repo": "org/m1", "rev": "1234567", "dim": 384, "onnx": "../../evil.onnx", "group": "en"}
    assert verify.verify_model(m) is False
    assert opened == [], "verify_model abrio un ONNX de fuera del dir del modelo"


def test_verify_model_rejects_unsafe_id(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """`id` se une a MODELS_DIR: `../` no puede mover la base (mismo guard que FIND-1003)."""
    monkeypatch.setattr(verify, "MODELS_DIR", tmp_path / "models")
    for evil_id in ("../../evil-model", "C:/tmp/evil", r"..\..\evil", "", ".."):
        m = {"id": evil_id, "repo": "org/m1", "rev": "1234567", "dim": 384, "onnx": "onnx/model.onnx", "group": "en"}
        assert verify.verify_model(m) is False, f"id {evil_id!r} aceptado"


# FIND-1005 (ronda 2): CUARTA union, la que corre en `main()` por defecto y en
# `--all` ANTES e independientemente de `verify_model`:
#   downloaded_any = any((MODELS_DIR / m["id"]).exists() for m in targets)
# con `id` del manifest (dato no confiable). Con `id="../../secret"` hace stat de
# `MODELS_DIR\..\..\secret`: oraculo de existencia de 1 bit fuera del arbol.
# El detector es un espia de `pathlib.Path.exists`, que registra TODA ruta
# sondeada (resuelta, para que no lo burle un `..` intermedio).
def _spy_path_exists(monkeypatch: pytest.MonkeyPatch) -> list[pathlib.Path]:
    seen: list[pathlib.Path] = []
    real = pathlib.Path.exists

    def spy(self: pathlib.Path, *args, **kwargs):
        try:
            seen.append(self.resolve())
        except (OSError, ValueError):  # pragma: no cover - ruta patologica
            seen.append(self)
        return real(self, *args, **kwargs)

    monkeypatch.setattr(pathlib.Path, "exists", spy)
    return seen


def _main_with_manifest(monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path, models: list[dict]) -> None:
    """`main()` aislado: manifest propio, MODELS_DIR y HERE en tmp (sin tocar el repo)."""
    monkeypatch.setattr(verify, "MODELS_DIR", tmp_path / "models")
    monkeypatch.setattr(verify, "HERE", tmp_path)  # verify.log -> tmp, no al repo
    monkeypatch.setattr(verify, "load_manifest", lambda: _minimal_manifest(models))
    monkeypatch.setattr(
        verify,
        "parse_args",
        lambda: SimpleNamespace(check=False, all=True, only=None, skip_exception=False),
    )


@pytest.mark.parametrize("evil_id", ["../../secret", r"..\..\secret", {"x": 1}])
def test_main_never_stats_outside_models_dir(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, evil_id: object
) -> None:
    """Un id malicioso/no-str no produce NINGUN stat fuera de MODELS_DIR (ni TypeError)."""
    models_dir = tmp_path / "models"
    models_dir.mkdir()
    escaped = (models_dir / evil_id).resolve() if isinstance(evil_id, str) else None  # type: ignore[arg-type]
    _main_with_manifest(
        monkeypatch,
        tmp_path,
        [{"id": evil_id, "repo": "org/x", "rev": "1234567", "dim": 384, "onnx": None, "group": "en"}],
    )
    seen = _spy_path_exists(monkeypatch)

    assert verify.main() == 1, "un id invalido debe FAIL, no salir 0"
    if escaped is not None:
        assert escaped not in seen, f"stat fuera de MODELS_DIR via id {evil_id!r}: {escaped} (oraculo)"
    assert not (tmp_path / "secret").exists()


def test_main_marks_downloaded_for_legit_model(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """El caso legitimo sigue sondeando MODELS_DIR/<id> y marca mode=downloaded."""
    models_dir = tmp_path / "models"
    (models_dir / "m1").mkdir(parents=True)
    _main_with_manifest(
        monkeypatch,
        tmp_path,
        [{"id": "m1", "repo": "org/m1", "rev": "1234567", "dim": 384, "onnx": None, "group": "en"}],
    )
    monkeypatch.setattr(verify, "verify_model", lambda m: True)
    seen = _spy_path_exists(monkeypatch)

    assert verify.main() == 0
    assert (models_dir / "m1").resolve() in seen, "el id legitimo debe sondearse"
    log = (tmp_path / "verify.log").read_text(encoding="utf-8")
    assert "mode: downloaded" in log, f"mode mal calculado:\n{log}"


# FIND-1003: `id` se usa como componente de ruta (`local_dir = MODELS_DIR / mid`,
# download.py:432) y `check_manifest` validaba el schema y los hashes pero no su
# FORMA. Un id con `..` mueve la base fuera de MODELS_DIR y el guard de FIND-1002
# valida contra esa base ya escapada (`contained=True`).
@pytest.mark.parametrize(
    "evil_id",
    ["../../etc", "../../../../Users/evil", "C:/tmp/x", r"..\..\x", "", ".", "..", "a/b", "org/model", "/abs", "C:tmp"],
)
def test_check_manifest_rejects_unsafe_id(
    evil_id: str, capsys: pytest.CaptureFixture[str]
) -> None:
    models = _sample_models()
    baseline = download.check_manifest(_minimal_manifest(models, default="m-co-1"))
    assert baseline is True, "el manifiesto de muestra debe pasar antes de mutar el id"
    capsys.readouterr()

    models[0]["id"] = evil_id
    assert download.check_manifest(_minimal_manifest(models, default="m-co-1")) is False

    err = capsys.readouterr().err
    assert f"FAIL id {evil_id!r}" in err, f"el error debe nombrar el id: {err!r}"


def test_check_manifest_rejects_non_string_id(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """Un id no-str no debe reventar con TypeError: FAIL limpio que lo nombra."""
    models = _sample_models()
    models[0]["id"] = ["m-en-1"]  # type: ignore[assignment]
    manifest = _minimal_manifest(models, default="m-co-1")
    assert download.check_manifest(manifest) is False
    err = capsys.readouterr().err
    assert "id" in err and "no es str" in err, err

    # Y end-to-end por --check (con --only, que indexa por id): rc != 0, sin traceback.
    manifest_file = tmp_path / "manifest.json"
    manifest_file.write_text(json.dumps(manifest), encoding="utf-8")
    monkeypatch.setattr(download, "MANIFEST", manifest_file)
    monkeypatch.setattr(download, "LOCK", tmp_path / "missing.lock")
    monkeypatch.setattr(sys, "argv", ["download.py", "--check", "--only", "m-co-1"])
    assert download.main() == 1


@pytest.mark.parametrize("evil_onnx", ["../../../evil.onnx", "C:/tmp/evil.onnx", r"..\evil.onnx"])
def test_check_manifest_rejects_unsafe_onnx(
    evil_onnx: str, capsys: pytest.CaptureFixture[str]
) -> None:
    """`onnx` es una ruta relativa dentro del dir del modelo: no puede escapar."""
    models = _sample_models()
    models[0]["onnx"] = evil_onnx
    assert download.check_manifest(_minimal_manifest(models, default="m-co-1")) is False
    err = capsys.readouterr().err
    assert f"FAIL {models[0]['id']!r}: onnx" in err, err


# FIND-1008: `id="bge-small-en-v1.5."` pasaba la regla de componente unico pero
# Windows normaliza el punto final y el nombre aliasa el directorio legitimo
# (`MODELS_DIR / "bge-small-en-v1.5." == MODELS_DIR / "bge-small-en-v1.5"`), asi que
# escribia ahi sin cruzar el guard. Igual `CON`/`NUL`/`PRN`/`AUX` (dispositivos).
@pytest.mark.parametrize(
    "evil_id",
    ["m-en-1.", "m-en-1 ", "m-en-1..", "m-en-1. ", "CON", "con", "CON.txt", "NUL", "PRN", "AUX", "COM1", "LPT9", "CONIN$", "COM¹", "CLOCK$", "m1:evil"],
)
def test_path_component_error_rejects_trailing_dot_space_and_reserved(
    evil_id: str,
) -> None:
    reason = download._path_component_error(evil_id)
    assert reason is not None, f"{evil_id!r} aceptado como componente de ruta"
    assert any(k in reason for k in ("punto o espacio", "reservado", "separador")), reason

    # El mismo valor tiene que tumbar el manifest completo, nombrando el id.
    models = _sample_models()
    models[0]["id"] = evil_id
    assert download.check_manifest(_minimal_manifest(models, default="m-co-1")) is False


def test_legit_ids_still_pass_component_rule() -> None:
    """Contraprueba: el punto INTERNO y los nombres normales siguen siendo validos."""
    for ok_id in ("bge-small-en-v1.5", "multilingual-e5-small", "m-en-1"):
        assert download._path_component_error(ok_id) is None, ok_id


def test_download_rejects_trailing_dot_id_without_writing_in_legit_dir(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """Contrato FIND-1008: `id="m1."` se RECHAZA y no toca `models/m1`."""
    legit = tmp_path / "models" / "m1"
    legit.mkdir(parents=True)
    marker = legit / "tokenizer.json"
    marker.write_bytes(b"{}")

    models = _sample_models()
    models[0]["id"] = "m1."
    manifest_file = tmp_path / "manifest.json"
    manifest_file.write_text(json.dumps(_minimal_manifest(models, default="m-co-1")), encoding="utf-8")

    monkeypatch.setattr(download, "MANIFEST", manifest_file)
    monkeypatch.setattr(download, "MODELS_DIR", tmp_path / "models")
    monkeypatch.setattr(download, "LOCK", tmp_path / "missing.lock")
    downloaded: list[dict] = []
    monkeypatch.setitem(
        sys.modules,
        "huggingface_hub",
        SimpleNamespace(
            HfApi=lambda: SimpleNamespace(repo_info=lambda *_a, **_kw: SimpleNamespace(sha="0" * 40)),
            snapshot_download=lambda **kw: downloaded.append(kw),
        ),
    )
    monkeypatch.setattr(sys, "argv", ["download.py", "--only", "m1."])

    assert download.main() == 1
    assert downloaded == [], "no debe descargar con un id que Windows normaliza"
    assert marker.read_bytes() == b"{}", "escribio en el directorio legitimo via alias"
    assert [p.name for p in legit.iterdir()] == ["tokenizer.json"], "dejo ficheros en el dir legitimo"
    err = capsys.readouterr().err
    assert "FAIL id 'm1.'" in err, err


# FIND-1008 (B2 del review P2-01): NTFS pliega mayusculas, asi que el string del id
# NO identifica el directorio. Dos ids que solo difieren en case resuelven al mismo
# sitio: `check_manifest` los aceptaba como distintos y la rama
# `delete_on_mismatch=True` borraba y rellenaba el dir legitimo con el repo del
# atacante. La comprobacion es sobre la ruta RESUELTA (casefold), no sobre una
# lista de payloads: cubre el par, el case-variant contra un dir existente y 8.3.
def test_manifest_case_variant_ids_collide_and_fail(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """Par `bge-small-en-v1.5` + `BGE-SMALL-EN-V1.5` en el manifest -> rechazo."""
    monkeypatch.setattr(download, "MODELS_DIR", tmp_path / "models")
    models = _sample_models()
    models[0]["id"] = "bge-small-en-v1.5"
    models[1]["id"] = "BGE-SMALL-EN-V1.5"

    assert download.check_manifest(_minimal_manifest(models, default="m-co-1")) is False
    err = capsys.readouterr().err
    assert "BGE-SMALL-EN-V1.5" in err and "colisionan" in err, err

    # Contraprueba: el par sin colision de case sigue verde.
    models[1]["id"] = "bge-base-en-v1.5"
    assert download.check_manifest(_minimal_manifest(models, default="m-co-1")) is True


@pytest.mark.skipif(os.name != "nt", reason="el plegado de mayusculas es de NTFS/APFS, no de ext4")
def test_download_rejects_case_variant_id_without_writing_in_legit_dir(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """Contrato: un id case-variant de un dir existente no escribe en el legitimo."""
    legit = tmp_path / "models" / "bge-small-en-v1.5"
    legit.mkdir(parents=True)
    marker = legit / "tokenizer.json"
    marker.write_bytes(b"{}")

    models = _sample_models()
    models[0]["id"] = "BGE-SMALL-EN-V1.5"
    manifest_file = tmp_path / "manifest.json"
    manifest_file.write_text(json.dumps(_minimal_manifest(models, default="m-co-1")), encoding="utf-8")

    monkeypatch.setattr(download, "MANIFEST", manifest_file)
    monkeypatch.setattr(download, "MODELS_DIR", tmp_path / "models")
    monkeypatch.setattr(download, "LOCK", tmp_path / "missing.lock")
    downloaded: list[dict] = []
    monkeypatch.setitem(
        sys.modules,
        "huggingface_hub",
        SimpleNamespace(
            HfApi=lambda: SimpleNamespace(repo_info=lambda *_a, **_kw: SimpleNamespace(sha="0" * 40)),
            snapshot_download=lambda **kw: downloaded.append(kw),
        ),
    )
    monkeypatch.setattr(sys, "argv", ["download.py", "--only", "BGE-SMALL-EN-V1.5"])

    assert download.main() == 1
    assert downloaded == [], "no debe descargar con un id que NTFS pliega al dir legitimo"
    assert marker.read_bytes() == b"{}", "escribio en el directorio legitimo via alias de case"
    assert [p.name for p in legit.iterdir()] == ["tokenizer.json"], "dejo ficheros en el dir legitimo"
    err = capsys.readouterr().err
    assert "aliasa el directorio existente" in err, err


# FIND-1009: `check_manifest` indexaba `manifest["models"]`/`m["id"]`/`m["group"]`
# sobre dato no confiable: `models: [{}]` -> KeyError 'group', `models: ["x"]` ->
# AttributeError, manifest `None` -> AttributeError. Todo eso es FAIL, no traceback.
@pytest.mark.parametrize(
    "malformed",
    [
        None,
        {},
        {"models": None},
        {"models": "nope"},
        {"models": [{}]},
        {"models": [{"id": "m1"}]},
        {"models": ["x"]},
        {"models": [{}] * 9},
        # B1 del review P2-01: `(manifest.get("models") or [])` con 42/3.5/True
        # devolvia el escalar y la comprehension reventaba con TypeError.
        {"models": 42},
        {"models": 3.5},
        {"models": True},
        3.5,
        True,
    ],
)
def test_check_manifest_fails_cleanly_on_malformed_manifest(
    malformed: object, capsys: pytest.CaptureFixture[str]
) -> None:
    assert download.check_manifest(malformed) is False  # type: ignore[arg-type]
    assert capsys.readouterr().err, "el FAIL debe explicarse en stderr"


@pytest.mark.parametrize(
    "raw",
    [
        '{"version": 1, "models": [{}]}',
        '{"version": 1, "models": 42}',
        "3.5",
        "true",
    ],
)
def test_check_manifest_malformed_manifest_has_no_traceback_via_check_flag(
    raw: str,
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """End-to-end `--check` con manifest roto: rc 1, mensaje, sin excepcion."""
    manifest_file = tmp_path / "manifest.json"
    manifest_file.write_text(raw, encoding="utf-8")
    monkeypatch.setattr(download, "MANIFEST", manifest_file)
    monkeypatch.setattr(download, "LOCK", tmp_path / "missing.lock")
    monkeypatch.setattr(sys, "argv", ["download.py", "--check", "--only", "m-co-1"])

    assert download.main() == 1
    err = capsys.readouterr().err
    assert "FAIL" in err, err


def test_check_flag_fails_cleanly_on_malformed_lock_entries(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """FIND-1009 adyacente: una entrada no-dict en `manifest.lock` daba AttributeError."""
    manifest_file = tmp_path / "manifest.json"
    manifest_file.write_text(json.dumps({"version": 1, "models": [{}]}), encoding="utf-8")
    lock_file = tmp_path / "manifest.lock"
    lock_file.write_text(json.dumps({"version": 1, "models": ["x", 7]}), encoding="utf-8")
    monkeypatch.setattr(download, "MANIFEST", manifest_file)
    monkeypatch.setattr(download, "LOCK", lock_file)
    monkeypatch.setattr(sys, "argv", ["download.py", "--check"])

    assert download.main() == 1
    err = capsys.readouterr().err
    assert "lock inválido" in err, err


# R1 del review P2-01: `Counter(m.get("group") for m in models)` con `group` no
# hasheable (lista/dict) -> TypeError: unhashable type, en vez de FAIL limpio.
@pytest.mark.parametrize("bad_group", [["x"], {"a": 1}, 7, None])
def test_check_manifest_fails_cleanly_on_unhashable_group(
    bad_group: object, capsys: pytest.CaptureFixture[str]
) -> None:
    models = _sample_models()
    models[0]["group"] = bad_group
    assert download.check_manifest(_minimal_manifest(models, default="m-co-1")) is False
    err = capsys.readouterr().err
    assert "grupos" in err or "falta 'group'" in err, err


# R2 del review P2-01: `merge_lock` era el cuarto consumidor del lock y lo leia
# crudo (`e["id"]`), asi que `--update-lock` reventaba con TypeError/KeyError en
# vez de regenerar. Ahora pasa por `load_lock_strict`.
@pytest.mark.parametrize(
    "raw",
    ['{"models": ["x", 7]}', "null", "[{}]", '{"models": [{}]}', "no-json", '{"version": 1}'],
)
def test_merge_lock_survives_malformed_previous_lock(
    raw: str, tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    lock_file = tmp_path / "manifest.lock"
    lock_file.write_text(raw, encoding="utf-8")
    monkeypatch.setattr(download, "LOCK", lock_file)

    merged = download.merge_lock({"version": 1, "models": [{"id": "m1"}]})
    assert [e["id"] for e in merged["models"]] == ["m1"]


def test_merge_lock_still_merges_a_valid_previous_lock(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Contraprueba: el merge legitimo (lock previo valido) sigue acumulando."""
    lock_file = tmp_path / "manifest.lock"
    lock_file.write_text(
        json.dumps({"version": 1, "models": [{"id": "m0", "repo": "o/m0", "rev": "1234567", "sha256": {}}]}),
        encoding="utf-8",
    )
    monkeypatch.setattr(download, "LOCK", lock_file)

    merged = download.merge_lock({"version": 1, "models": [{"id": "m1"}]})
    assert [e["id"] for e in merged["models"]] == ["m0", "m1"]


def test_download_rejects_unsafe_id_before_touching_disk(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """El camino de DESCarga (no solo --check) debe fallar antes de crear nada."""
    evil = "../../../../evil-model"
    models = _sample_models()
    models[0]["id"] = evil
    manifest_file = tmp_path / "manifest.json"
    manifest_file.write_text(json.dumps(_minimal_manifest(models, default="m-co-1")), encoding="utf-8")
    models_dir = tmp_path / "models"

    monkeypatch.setattr(download, "MANIFEST", manifest_file)
    monkeypatch.setattr(download, "MODELS_DIR", models_dir)
    monkeypatch.setattr(download, "LOCK", tmp_path / "missing.lock")
    downloaded: list[dict] = []
    monkeypatch.setitem(
        sys.modules,
        "huggingface_hub",
        SimpleNamespace(
            HfApi=lambda: SimpleNamespace(repo_info=lambda *_a, **_kw: SimpleNamespace(sha="0" * 40)),
            snapshot_download=lambda **kw: downloaded.append(kw),
        ),
    )
    monkeypatch.setattr(sys, "argv", ["download.py", "--only", evil])

    assert download.main() != 0
    err = capsys.readouterr().err
    assert f"FAIL id {evil!r}" in err, f"debe fallar por el id, no por el lock ausente: {err!r}"
    assert downloaded == [], "no debe intentar descargar con un id que escapa"
    assert not models_dir.exists(), "no debe crear el arbol de modelos"
    assert not (tmp_path / "evil-model").exists(), "no debe crear la base escapada"


def test_repo_manifest_passes_check_manifest(capsys: pytest.CaptureFixture[str]) -> None:
    """Blast radius FIND-1003: los 10 ids reales deben seguir cargando."""
    manifest = json.loads((HERE / "manifest.json").read_text(encoding="utf-8"))
    assert download.check_manifest(manifest) is True
    assert len(manifest["models"]) == 10
    # Decision medida, no asumida: ningun id real trae separador, asi que la regla
    # es "componente unico" y no "relativo contenido".
    for m in manifest["models"]:
        assert download._path_component_error(m["id"]) is None, m["id"]


def test_download_fail_closed_without_update_lock(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    good_onnx = b"good-onnx-content"
    good_tok = b"good-tokenizer-content"
    bad_onnx = b"tampered-onnx-content"

    manifest = _minimal_manifest(
        [
            {
                "id": "m1",
                "repo": "org/m1",
                "rev": "1234567",
                "dim": 384,
                "size_onnx_mb": 10,
                "size_hf_mb": 10,
                "onnx": "onnx/model.onnx",
                "langs": ["en"],
                "license": "MIT",
                "group": "en",
            }
        ],
        default="m1",
    )
    lock_data = {
        "version": 1,
        "models": [
            {
                "id": "m1",
                "repo": "org/m1",
                "rev": "1234567",
                "sha256": {
                    "onnx/model.onnx": _sha256_bytes(good_onnx),
                    "tokenizer.json": _sha256_bytes(good_tok),
                },
            }
        ],
    }

    manifest_file = tmp_path / "manifest.json"
    lock_file = tmp_path / "manifest.lock"
    models_dir = tmp_path / "models"
    manifest_file.write_text(json.dumps(manifest), encoding="utf-8")
    original_lock_text = json.dumps(lock_data, indent=2) + "\n"
    lock_file.write_text(original_lock_text, encoding="utf-8")

    monkeypatch.setattr(download, "MANIFEST", manifest_file)
    monkeypatch.setattr(download, "LOCK", lock_file)
    monkeypatch.setattr(download, "MODELS_DIR", models_dir)

    # Inject fake huggingface_hub so download.py runs completely offline
    state = {"payload": bad_onnx}

    class FakeHfApi:
        def repo_info(self, repo, repo_type="model"):
            return SimpleNamespace(sha="fffffff9999999")

    def fake_snapshot_download(repo_id, revision, local_dir, allow_patterns):
        d = pathlib.Path(local_dir)
        (d / "onnx").mkdir(parents=True, exist_ok=True)
        (d / "onnx" / "model.onnx").write_bytes(state["payload"])
        (d / "tokenizer.json").write_bytes(good_tok)

    fake_hf_mod = SimpleNamespace(HfApi=FakeHfApi, snapshot_download=fake_snapshot_download)
    monkeypatch.setitem(sys.modules, "huggingface_hub", fake_hf_mod)

    # Tampered download WITHOUT --update-lock -> must fail, delete bad file, and NOT mutate manifest.lock
    monkeypatch.setattr(sys, "argv", ["download.py", "--only", "m1"])
    rc = download.main()
    assert rc != 0
    assert lock_file.read_text(encoding="utf-8") == original_lock_text
    assert not (models_dir / "m1" / "onnx" / "model.onnx").exists()

    # Good download WITHOUT --update-lock -> must pass and NOT mutate manifest.lock
    state["payload"] = good_onnx
    monkeypatch.setattr(sys, "argv", ["download.py", "--only", "m1"])
    rc = download.main()
    assert rc == 0
    assert lock_file.read_text(encoding="utf-8") == original_lock_text
    assert (models_dir / "m1" / "onnx" / "model.onnx").exists()

    # Tampered download WITH --update-lock -> explicitly updates manifest.lock
    state["payload"] = bad_onnx
    # Clean dir so snapshot_download writes fresh tampered payload
    (models_dir / "m1" / "onnx" / "model.onnx").unlink()
    monkeypatch.setattr(sys, "argv", ["download.py", "--only", "m1", "--update-lock"])
    rc = download.main()
    assert rc == 0
    updated_lock = json.loads(lock_file.read_text(encoding="utf-8"))
    assert updated_lock["models"][0]["sha256"]["onnx/model.onnx"] == _sha256_bytes(bad_onnx)


def test_download_rejects_404_main_fallback_without_update_lock(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    manifest = _minimal_manifest(
        [
            {
                "id": "m1",
                "repo": "org/m1",
                "rev": "1234567",
                "dim": 384,
                "size_onnx_mb": 10,
                "size_hf_mb": 10,
                "onnx": "onnx/model.onnx",
                "langs": ["en"],
                "license": "MIT",
                "group": "en",
            }
        ],
        default="m1",
    )
    lock_data = {
        "version": 1,
        "models": [
            {
                "id": "m1",
                "repo": "org/m1",
                "rev": "1234567",
                "sha256": {
                    "onnx/model.onnx": _sha256_bytes(b"good"),
                    "tokenizer.json": _sha256_bytes(b"tok"),
                },
            }
        ],
    }
    manifest_file = tmp_path / "manifest.json"
    lock_file = tmp_path / "manifest.lock"
    models_dir = tmp_path / "models"
    manifest_file.write_text(json.dumps(manifest), encoding="utf-8")
    lock_file.write_text(json.dumps(lock_data), encoding="utf-8")

    monkeypatch.setattr(download, "MANIFEST", manifest_file)
    monkeypatch.setattr(download, "LOCK", lock_file)
    monkeypatch.setattr(download, "MODELS_DIR", models_dir)

    fallback_called = False

    class FakeHfApi:
        def repo_info(self, repo, repo_type="model"):
            nonlocal fallback_called
            fallback_called = True
            return SimpleNamespace(sha="fffffff9999999")

    def fake_snapshot_download(repo_id, revision, local_dir, allow_patterns):
        raise RuntimeError("404 Revision Not Found")

    monkeypatch.setitem(sys.modules, "huggingface_hub", SimpleNamespace(HfApi=FakeHfApi, snapshot_download=fake_snapshot_download))
    monkeypatch.setattr(sys, "argv", ["download.py", "--only", "m1"])
    rc = download.main()
    assert rc != 0
    assert fallback_called is False
    assert json.loads(manifest_file.read_text(encoding="utf-8"))["models"][0]["rev"] == "1234567"

