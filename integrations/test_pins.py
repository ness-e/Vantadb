"""FIND-84 + FIND-582 M-15: pins con upper-bound por adapter y pin de `vantadb-py` gateado.

Lee los 9 `integrations/*/pyproject.toml` y exige tres cosas:

1. Cada dependencia de framework (toda dep que no sea `vantadb-py`) declara un
   techo `<X` (PEP 440). `vantadb-py` queda exenta de este gate porque se
   verifica aparte (ver 2).
2. M-15/FIND-1041: el pin de `vantadb-py` sí está gateado — cada adapter debe
   declarar piso `>=` y techo `<` explícitos, DERIVADOS de la versión workspace
   (piso = versión workspace; techo = minor siguiente en 0.x). No hay pisos
   permitidos por adapter ni lista que actualizar a mano: el piso y el techo
   esperados se calculan desde el `Cargo.toml` raíz (ver
   `EXPECTED_VANTADB_FLOOR` / `VANTADB_CEILING` abajo), igual que en
   `sync-workspace-version.mjs`.
3. FIND-451: ninguna distribución de `integrations/*` reusa el nombre PyPI
   canónico de un provider (`providers/*/pyproject.toml`) — dos wheels con el
   mismo `[project].name` colisionan en un `python -m build` + upload manual.

Corre offline: solo parsea TOML, sin resolver ni descargar nada.
"""
from __future__ import annotations

import ast
import tomllib
from pathlib import Path

import pytest
from packaging.requirements import Requirement
from packaging.utils import canonicalize_name

ROOT = Path(__file__).resolve().parent
ADAPTERS = sorted(p.name for p in ROOT.iterdir() if (p / "pyproject.toml").is_file())
# 9 adapters esperados (vantadb_shared no es distribuible: va force-include
# dentro de los wheels ollama/openai y no tiene pyproject propio).
EXPECTED = ["crewai", "dspy", "haystack", "langchain", "letta", "llamaindex", "mem0", "ollama", "openai"]

# M-15: canonical ceiling + floor for the `vantadb-py` pin.
# FIND-1041: both bounds DERIVE from the workspace version (same rule as
# sync-workspace-version.mjs) — a per-adapter hardcoded floor map reintroduced
# exactly the drift this gate exists to catch.
def _workspace_version() -> str:
    data = tomllib.loads((ROOT.parent / "Cargo.toml").read_text(encoding="utf-8"))
    return data["workspace"]["package"]["version"]


def _expected_ceiling(version: str) -> str:
    major_s, minor_s = version.split(".")[:2]
    major, minor = int(major_s), int(minor_s)
    return f"<0.{minor + 1}.0" if major == 0 else f"<{major + 1}.0.0"


WORKSPACE_VERSION = _workspace_version()
VANTADB_CEILING = _expected_ceiling(WORKSPACE_VERSION)
EXPECTED_VANTADB_FLOOR = WORKSPACE_VERSION


def _project(adapter: str) -> dict:
    return tomllib.loads(
        (ROOT / adapter / "pyproject.toml").read_text(encoding="utf-8")
    )["project"]


def _deps(adapter: str) -> list[str]:
    return _project(adapter)["dependencies"]


def _framework_deps(adapter: str) -> list[str]:
    return [d for d in _deps(adapter) if not d.startswith("vantadb-py")]


def _vantadb_req(adapter: str) -> Requirement:
    pins = [d for d in _deps(adapter) if d.startswith("vantadb-py")]
    assert len(pins) == 1, f"{adapter}: expected exactly one vantadb-py dep, got {pins}"
    return Requirement(pins[0])


def test_nine_adapters_present():
    assert ADAPTERS == EXPECTED, f"matriz cambió: {ADAPTERS}"


@pytest.mark.parametrize("adapter", EXPECTED)
def test_framework_deps_have_upper_bound(adapter: str):
    missing = []
    for dep in _framework_deps(adapter):
        req = Requirement(dep)
        if not any(op in ("<", "<=", "==", "~=") for op in {s.operator for s in req.specifier}):
            missing.append(dep)
    assert not missing, f"{adapter}: sin upper-bound: {missing}"


@pytest.mark.parametrize("adapter", EXPECTED)
def test_vantadb_pin_has_floor_and_ceiling(adapter: str):
    """M-15: the `vantadb-py` pin is gated too — explicit floor + canonical
    ceiling on every adapter (previously only framework ceilings were gated
    and the `>=0.5.0` provider floor went unchecked)."""
    req = _vantadb_req(adapter)
    specifiers = {(s.operator, s.version) for s in req.specifier}
    floors = {v for op, v in specifiers if op in (">=", ">")}
    ceilings = {v for op, v in specifiers if op in ("<", "<=")}
    assert floors, f"{adapter}: vantadb-py sin piso (>=): {req}"
    assert ceilings, f"{adapter}: vantadb-py sin techo (<): {req}"
    assert ("<", VANTADB_CEILING.lstrip("<")) in specifiers, (
        f"{adapter}: techo de vantadb-py {req} != canónico {VANTADB_CEILING}"
    )
    expected_floor = EXPECTED_VANTADB_FLOOR
    assert expected_floor in floors, (
        f"{adapter}: piso de vantadb-py {sorted(floors)} != esperado >={expected_floor}"
    )


def test_adapters_do_not_reuse_provider_distribution_names():
    """FIND-451: los twins no pueden declarar el nombre canónico de un provider.

    El nombre del MÓDULO puede compartirse (`vantadb_openai` existe en la
    integración y en el provider), pero la DISTRIBUCIÓN no: dos wheels con el
    mismo `[project].name` colisionan en un `python -m build` + upload manual.
    Los nombres canónicos se derivan de `providers/*/pyproject.toml` para no
    mantener una segunda lista que driftee, y se comparan normalizados (PEP
    503: `vantadb_openai` ≡ `vantadb-openai`).
    """
    provider_names = {
        canonicalize_name(
            tomllib.loads(path.read_text(encoding="utf-8"))["project"]["name"]
        )
        for path in (ROOT.parent / "providers").glob("*/pyproject.toml")
    }
    assert provider_names, "providers/ sin pyproject.toml: el gate quedaría vacuo"
    names = {
        adapter: canonicalize_name(_project(adapter)["name"]) for adapter in ADAPTERS
    }
    collisions = {
        adapter: name for adapter, name in names.items() if name in provider_names
    }
    assert not collisions, (
        f"integrations declaran el nombre de distribución de un provider: {collisions}"
    )
    assert len(set(names.values())) == len(names), (
        f"distribuciones duplicadas entre integraciones: {names}"
    )


@pytest.mark.parametrize("adapter", EXPECTED)
def test_adapter_exports_version_matching_distribution_name(adapter: str):
    """FIND-1170: every adapter defines and exports `__version__` derived from
    its own `[project].name` via `importlib.metadata.version(...)` (so the
    source-only twins resolve `vantadb-ollama-adapter` / `vantadb-openai-adapter`,
    not the Rust providers' PyPI names)."""
    init_path = ROOT / adapter / f"vantadb_{adapter}" / "__init__.py"
    source = init_path.read_text(encoding="utf-8")
    tree = ast.parse(source, filename=str(init_path))
    expected_dist = _project(adapter)["name"]

    version_calls = [
        node.args[0].value
        for node in ast.walk(tree)
        if isinstance(node, ast.Call)
        and isinstance(node.func, ast.Name)
        and node.func.id == "_version"
        and node.args
        and isinstance(node.args[0], ast.Constant)
        and isinstance(node.args[0].value, str)
    ]
    assert version_calls == [expected_dist], (
        f"{adapter}: expected _version({expected_dist!r}) in {init_path}, got {version_calls}"
    )

    assigns_version = any(
        isinstance(node, ast.Assign)
        and any(isinstance(t, ast.Name) and t.id == "__version__" for t in node.targets)
        for node in ast.walk(tree)
    )
    assert assigns_version, f"{adapter}: __version__ not assigned in {init_path}"

    has_all_version = any(
        isinstance(node, ast.Assign)
        and any(isinstance(t, ast.Name) and t.id == "__all__" for t in node.targets)
        and any(
            isinstance(elt, ast.Constant) and elt.value == "__version__"
            for elt in ast.walk(node.value)
        )
        for node in ast.walk(tree)
    )
    assert has_all_version, f"{adapter}: '__version__' missing from __all__ in {init_path}"
