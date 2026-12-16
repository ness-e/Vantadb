#!/usr/bin/env python3
"""DX-10: clean-install certification for VantaDB (offline, artifact-based).

What this certifies, with no network and no public registry:

  Canal 1  Python SDK     local wheel (pip wheel) -> clean venv ->
                          install from the local wheelhouse (--no-index) -> CRUD
  Canal 2  TS/WASM SDK    npm pack -> install the tarball with npm while the
                          registry is unreachable -> Client.open({backend: "wasm"}) quickstart
  Canal 3  Node native    same packed tarball -> NativeVantaDB quickstart
  Canal 4  CLI installers install.ps1/install.sh --dry-run chain parse +
                          local vanta-cli CRUD (source-tree smoke, no download)
  Canal 5  MCP server     local cargo build artifact (target/) MCP handshake + tools

What this does NOT certify: installation FROM public registries (PyPI, npm,
crates.io) or release-asset download/checksum. Post-release that is covered by
two different things, and only the second one installs:

    pwsh scripts/verify-release.ps1 -Tag v<version> -Smoke
        -> release assets + sha256 + registry LIVENESS (metadata GET; it does
           not install anything)
    PUBLISH.md "Post-release verification" 2 (manual clean-machine smoke)
        -> the step that actually installs from PyPI/npm on a clean machine

Every channel reports ``registry_install: false`` and its ``artifact_source``.
Exit codes: 0 = every channel PASS, 1 = at least one FAIL, 2 = DEGRADED (a
prerequisite was missing, so that channel certified nothing).
"""

import argparse
import datetime
import json
import os
import pathlib
import platform
import queue
import shutil
import subprocess
import sys
import tempfile
import threading
import time

# Ensure stdout handles UTF-8 on Windows consoles without charmap crash
if hasattr(sys.stdout, "reconfigure"):
    try:
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    except (OSError, ValueError):
        pass

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
IS_WINDOWS = platform.system() == "Windows"
EXE = ".exe" if IS_WINDOWS else ""
DEFAULT_TIMEOUT_S = 3600
MCP_STEP_TIMEOUT_S = 30
DEFAULT_REPORT_NAME = "dx10-clean-installs-report.json"

# The registry a child process must never reach. A localhost discard port
# fails fast (connection refused) instead of hanging on a DNS timeout.
UNREACHABLE_REGISTRY = "http://127.0.0.1:9"


# ---------------------------------------------------------------------------
# Process helpers
# ---------------------------------------------------------------------------

def clean_env(**overrides):
    """Return the environment for a child process, without source-tree leaks.

    ``PYTHONPATH``/``PYTHONHOME`` are dropped on purpose: a certification that
    inherits them can import the source tree and pass without an install.
    """
    env = os.environ.copy()
    for leaked in ("PYTHONPATH", "PYTHONHOME", "PYTHONOPTIMIZE"):
        env.pop(leaked, None)
    # Any accidental network call must fail loudly: point every proxy at a
    # closed local port. Flags alone (`--no-index`, `--offline`) can be lost
    # in a refactor; an unreachable proxy cannot be silently bypassed.
    for proxy in ("HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY",
                  "http_proxy", "https_proxy", "all_proxy",
                  "npm_config_proxy", "npm_config_https_proxy"):
        env[proxy] = UNREACHABLE_REGISTRY
    env["NO_PROXY"] = ""
    env["no_proxy"] = ""
    env.update({key: str(value) for key, value in overrides.items()})
    return env


def run(cmd, cwd=None, env=None, timeout=DEFAULT_TIMEOUT_S):
    """Run an argv list (never a shell string) and capture its text output."""
    try:
        return subprocess.run(
            [str(part) for part in cmd],
            cwd=str(cwd) if cwd else None,
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return subprocess.CompletedProcess(cmd, returncode=-1, stdout="", stderr=str(exc))


def tail(text, lines=8):
    """Last lines of a process output, for assertion details."""
    if not text:
        return ""
    return "\n".join(str(text).strip().splitlines()[-lines:])


def npm_cmd():
    """Argv prefix that runs npm on this platform (npm is a .cmd on Windows)."""
    npm = shutil.which("npm")
    if not npm:
        return None
    if IS_WINDOWS and npm.lower().endswith((".cmd", ".bat")):
        return ["cmd", "/c", npm]
    return [npm]


def venv_python(venv_dir):
    """Path of the interpreter inside a venv."""
    return pathlib.Path(venv_dir) / ("Scripts/python.exe" if IS_WINDOWS else "bin/python")


class LineReader:
    """Read a child process pipe line by line, with a timeout per read.

    ``stream.readline()`` has no timeout, so a server that never answers
    blocks the certification forever. A pump thread feeds a queue and the
    consumer waits on it with a deadline instead.
    """

    def __init__(self, stream):
        self._queue = queue.Queue()
        threading.Thread(target=self._pump, args=(stream,), daemon=True).start()

    def _pump(self, stream):
        for line in stream:
            self._queue.put(line)
        self._queue.put(None)

    def readline(self, timeout):
        """Next line, or None when the deadline expires or the pipe closes."""
        try:
            return self._queue.get(timeout=timeout)
        except queue.Empty:
            return None


# ---------------------------------------------------------------------------
# Result model
# ---------------------------------------------------------------------------

def assertion(name, passed, detail):
    """One checked assertion of a channel."""
    return {"name": name, "passed": bool(passed), "detail": detail}


def skipped(name, detail):
    """An assertion that could not run: it certifies nothing, it does not fail."""
    return {"name": name, "passed": None, "skipped": True, "detail": detail}


def channel(channel_id, name, artifact_source, assertions, details=None,
            degraded_reason=None, duration_ms=None):
    """Build one channel result.

    Status rules: any failed assertion -> FAIL; otherwise a skipped assertion
    or an explicit reason -> DEGRADED; otherwise PASS. A channel never reports
    PASS for a check that did not run.
    """
    failed = any(item["passed"] is False for item in assertions)
    incomplete = any(item.get("skipped") for item in assertions) or bool(degraded_reason)
    if failed:
        status = "FAIL"
    elif incomplete:
        status = "DEGRADED"
    else:
        status = "PASS"
    result = {
        "channel_id": channel_id,
        "name": name,
        "status": status,
        "registry_install": False,
        "artifact_source": artifact_source,
        "duration_ms": round(duration_ms, 2) if duration_ms is not None else None,
        "assertions": assertions,
        "details": details or {},
    }
    if degraded_reason:
        result["degraded_reason"] = degraded_reason
    return result


def last_json_line(stdout):
    """Parse the last JSON object printed by a quickstart script."""
    for line in reversed(str(stdout or "").splitlines()):
        line = line.strip()
        if line.startswith("{"):
            try:
                return json.loads(line)
            except json.JSONDecodeError:
                continue
    return None


# ---------------------------------------------------------------------------
# Canal 1 - Python SDK: wheel -> clean venv -> local wheelhouse
# ---------------------------------------------------------------------------

PY_CRUD_SCRIPT = r"""import json
import sys

import vantadb as vdb


def check(condition, message):
    # An explicit check, not an assert: asserts vanish under python -O and
    # the certification would print OK without validating anything.
    if not condition:
        raise SystemExit(f"CHECK FAILED: {message}")


db_path = sys.argv[1]
module_file = vdb.__file__
db = vdb.Client(db_path)

rec = db.put(
    "dx10",
    "k1",
    "VantaDB clean install verification payload",
    vector=[0.1, 0.2, 0.3, 0.4],
    metadata={"channel": "python"},
)
check(rec.key == "k1", f"Expected key k1, got {rec.key}")
check(rec.payload == "VantaDB clean install verification payload", "put payload mismatch")

got = db.memory.get("dx10", "k1") if hasattr(db, "memory") else db.get("dx10", "k1")
check(got is not None, "get returned None")
check(got.payload == "VantaDB clean install verification payload", got.payload)

hits = db.search(
    "dx10",
    query_vector=[0.1, 0.2, 0.3, 0.4],
    text_query="clean install verification",
    top_k=5,
)
check(len(hits) >= 1, f"Expected at least 1 hit, got {len(hits)}")
hit_key = getattr(hits[0], "key", getattr(getattr(hits[0], "record", None), "key", None))
check(hit_key == "k1", f"Expected top hit k1, got {hit_key}")

res = db.forget("dx10", "k1", mode="certified")
check(res["mode"] == "certified", f"Mode mismatch: {res['mode']}")
check(len(res["certificates"]) >= 1, "No purge certificate emitted")
cert = json.loads(res["certificates"][0])
cert_sha = cert.get("integrity", {}).get("sha256")
check(bool(cert_sha) and len(cert_sha) == 64, f"Invalid certificate sha256: {cert_sha}")

after = db.memory.get("dx10", "k1") if hasattr(db, "memory") else db.get("dx10", "k1")
check(after is None, f"Expected None after forget, got {after}")

db.close()
print(json.dumps({
    "status": "OK",
    "module": module_file,
    "cert_sha256": cert_sha,
    "hits_count": len(hits),
}))
"""


def _build_python_wheel(workdir, assertions, details):
    """Build the Python SDK wheel from the local source, offline."""
    wheelhouse = workdir / "wheelhouse"
    wheelhouse.mkdir()
    probe = run([sys.executable, "-c", "import maturin"], env=clean_env(), timeout=60)
    if probe.returncode != 0:
        assertions.append(skipped(
            "local_wheel_built",
            "maturin is not importable by this interpreter; install it to build the wheel",
        ))
        return None
    proc = run(
        [sys.executable, "-m", "pip", "wheel", "--no-deps", "--no-build-isolation",
         "--wheel-dir", str(wheelhouse), str(REPO_ROOT / "vantadb-python")],
        cwd=REPO_ROOT,
        env=clean_env(CARGO_NET_OFFLINE="true"),
    )
    wheels = sorted(wheelhouse.glob("vantadb_py-*.whl"))
    ok = proc.returncode == 0 and len(wheels) == 1
    assertions.append(assertion(
        "local_wheel_built",
        ok,
        f"exit {proc.returncode}; wheels={[w.name for w in wheels]}"
        + ("" if ok else f"; stderr: {tail(proc.stderr)}"),
    ))
    if not ok:
        return None
    details["wheel"] = wheels[0].name
    return wheels[0]


def _install_wheel_in_clean_venv(workdir, wheelhouse, assertions):
    """Create a fresh venv and install the wheel from the local wheelhouse."""
    venv_dir = workdir / "venv"
    proc = run([sys.executable, "-m", "venv", str(venv_dir)], env=clean_env(), timeout=600)
    py = venv_python(venv_dir)
    created = proc.returncode == 0 and py.exists()
    assertions.append(assertion(
        "clean_venv_created",
        created,
        f"exit {proc.returncode}; python={py}" + ("" if created else f"; stderr: {tail(proc.stderr)}"),
    ))
    if not created:
        return None
    proc = run(
        [str(py), "-m", "pip", "install", "--no-index", "--find-links", str(wheelhouse),
         "vantadb-py"],
        env=clean_env(),
        timeout=600,
    )
    ok = proc.returncode == 0
    assertions.append(assertion(
        "installed_from_local_wheelhouse",
        ok,
        f"exit {proc.returncode}; pip --no-index (unresolvable registry)"
        + ("" if ok else f"; stderr: {tail(proc.stderr)}"),
    ))
    return py if ok else None


def _run_python_crud(workdir, py, assertions, details):
    """Run the SDK CRUD script with the venv interpreter, no PYTHONPATH."""
    script = workdir / "verify_py.py"
    script.write_text(PY_CRUD_SCRIPT, encoding="utf-8")
    proc = run([str(py), str(script), str(workdir / "py_db")], cwd=workdir, env=clean_env())
    result = last_json_line(proc.stdout)
    ok = proc.returncode == 0 and result is not None
    assertions.append(assertion(
        "sdk_crud_roundtrip",
        ok,
        f"exit {proc.returncode}; put/get/search/forget(certified)/absent"
        + ("" if ok else f"; stderr: {tail(proc.stderr)}"),
    ))
    if not ok:
        details["stdout"] = proc.stdout
        details["stderr"] = proc.stderr
        return
    module_file = str(result.get("module", ""))
    assertions.append(assertion(
        "imported_from_venv_not_source_tree",
        "site-packages" in module_file,
        f"vantadb.__file__={module_file}",
    ))
    details["module"] = module_file
    details["cert_sha256"] = result.get("cert_sha256")
    details["hits_count"] = result.get("hits_count")


def verify_channel_1_python(workdir):
    """Canal 1 - Python SDK installed from a locally built wheel in a clean venv."""
    start = time.perf_counter()
    workdir.mkdir(parents=True, exist_ok=True)
    assertions, details = [], {}
    wheel = _build_python_wheel(workdir, assertions, details)
    py = None
    if wheel is not None:
        py = _install_wheel_in_clean_venv(workdir, wheel.parent, assertions)
    if py is not None:
        _run_python_crud(workdir, py, assertions, details)
    return channel(
        1,
        "Canal 1 - Python SDK (vantadb-py) from a local wheel",
        "local wheel built with maturin (pip wheel), installed with --no-index",
        assertions,
        details,
        duration_ms=(time.perf_counter() - start) * 1000,
    )


# ---------------------------------------------------------------------------
# Canales 2-3 - JS package: npm pack -> offline tarball install
# ---------------------------------------------------------------------------

WASM_QUICKSTART = r"""import { Client } from "vantadb";

const resolved = import.meta.resolve("vantadb");
if (!resolved.includes("node_modules")) throw new Error("resolved outside node_modules: " + resolved);

const db = await Client.open({ backend: "wasm" });
try {
  const payload = "WASM clean install verification payload";
  const rec = await db.put({ namespace: "dx10", key: "k1", payload, vector: [0.1, 0.2, 0.3, 0.4], metadata: { channel: "wasm" } });
  if (!rec || rec.key !== "k1") throw new Error("put failed: " + JSON.stringify(rec));

  const got = await db.get({ namespace: "dx10", key: "k1" });
  if (!got || got.payload !== payload) throw new Error("get failed: " + JSON.stringify(got));

  const hits = await db.search({ namespace: "dx10", query_vector: [0.1, 0.2, 0.3, 0.4], text_query: "clean install verification", top_k: 5 });
  if (!hits || hits.length < 1) throw new Error("search hits < 1: " + hits?.length);

  const cert = await db.forget({ namespace: "dx10", key: "k1", mode: "certified" });
  if (!cert || cert.status !== "purged") throw new Error("invalid cert: " + JSON.stringify(cert));
  const sha = cert.integrity?.sha256;
  if (!sha || sha.length !== 64) throw new Error("invalid cert sha: " + sha);

  const after = await db.get({ namespace: "dx10", key: "k1" });
  if (after !== null) throw new Error("expected null after forget: " + JSON.stringify(after));

  console.log(JSON.stringify({ status: "OK", module: resolved, cert_sha256: sha, hits_count: hits.length }));
} finally {
  await db.close();
}
"""

NATIVE_QUICKSTART = r"""import { NativeVantaDB } from "vantadb";

const resolved = import.meta.resolve("vantadb");
if (!resolved.includes("node_modules")) throw new Error("resolved outside node_modules: " + resolved);

const db = await NativeVantaDB.connect(":memory:");
try {
  const payload = "Native clean install verification payload";
  const rec = await db.put({ namespace: "dx10", key: "k1", payload, vector: [0.1, 0.2, 0.3, 0.4] });
  if (!rec || rec.key !== "k1") throw new Error("put failed: " + JSON.stringify(rec));

  const got = await db.get({ namespace: "dx10", key: "k1" });
  if (!got || got.payload !== payload) throw new Error("get failed: " + JSON.stringify(got));

  const hits = await db.search({ namespace: "dx10", query_vector: [0.1, 0.2, 0.3, 0.4], text_query: "clean install verification", top_k: 5 });
  if (!hits || hits.length < 1) throw new Error("search hits < 1: " + hits?.length);

  const cert = await db.forget({ namespace: "dx10", key: "k1", mode: "certified" });
  if (!cert || cert.status !== "purged") throw new Error("invalid cert: " + JSON.stringify(cert));
  const sha = cert.integrity?.sha256;
  if (!sha || sha.length !== 64) throw new Error("invalid cert sha: " + sha);

  const after = await db.get({ namespace: "dx10", key: "k1" });
  if (after !== null) throw new Error("expected null after forget: " + JSON.stringify(after));

  console.log(JSON.stringify({ status: "OK", module: resolved, cert_sha256: sha, hits_count: hits.length }));
} finally {
  await db.close();
}
"""


def _copy_ts_package(workdir, assertions):
    """Copy vantadb/ts to a temp dir and populate its gitignored vendor/ output."""
    ts_src = REPO_ROOT / "vantadb" / "ts"
    ts_copy = workdir / "vantadb-ts"
    ignore = shutil.ignore_patterns("node_modules", ".git")
    shutil.copytree(ts_src, ts_copy, ignore=ignore)
    if not (ts_copy / "dist" / "index.js").exists():
        assertions.append(skipped(
            "ts_dist_present",
            f"build output missing: {ts_src / 'dist'}; run `npm run build` in vantadb/ts",
        ))
        return None
    assertions.append(assertion("ts_dist_present", True, "dist/index.js copied from the local build"))

    vendor_wasm = ts_copy / "vendor" / "wasm"
    wasm_pkg = REPO_ROOT / "vantadb" / "wasm" / "pkg"
    if not (wasm_pkg / "vantadb_wasm.js").exists():
        assertions.append(skipped(
            "vendor_wasm_ready",
            f"{wasm_pkg} has no vantadb_wasm.js; build the wasm package",
        ))
        return None
    # Always copy from the repo's build output, never reuse a vendor/ that may
    # be stale or untracked state the repo does not reproduce. wasm-pack writes
    # a `.gitignore` (`*`) into pkg/: npm pack honours nested ignores even for a
    # directory listed in `files`, so copying it would drop the whole vendor.
    shutil.copytree(
        wasm_pkg,
        vendor_wasm,
        dirs_exist_ok=True,
        ignore=shutil.ignore_patterns(".gitignore"),
    )
    assertions.append(assertion("vendor_wasm_ready", True, "vendor/wasm populated from vantadb/wasm/pkg"))

    native_src = REPO_ROOT / "vantadb" / "native"
    native_copy = workdir / "native"
    shutil.copytree(native_src, native_copy, ignore=shutil.ignore_patterns("node_modules", "target"))
    vendor_native = ts_copy / "vendor" / "native"
    if not (vendor_native / "index.js").exists():
        proc = run(["node", str(ts_copy / "scripts" / "vendor-native.mjs")], cwd=ts_copy, env=clean_env())
        if proc.returncode != 0:
            assertions.append(skipped("vendor_native_ready", f"vendor-native.mjs failed: {tail(proc.stderr)}"))
            return None
    node_files = list(vendor_native.glob("*.node"))
    assertions.append(assertion(
        "vendor_native_ready",
        bool(node_files),
        f"{len(node_files)} .node prebuilt(s) in vendor/native",
    ))
    return ts_copy


def _pack_js_package(ts_copy, workdir, assertions):
    """npm pack the copied TS package and return the tarball path."""
    npm = npm_cmd()
    if npm is None:
        assertions.append(skipped("npm_pack", "npm is not on PATH"))
        return None
    pack_dir = workdir / "pack"
    pack_dir.mkdir()
    proc = run(npm + ["pack", "--pack-destination", str(pack_dir)], cwd=ts_copy, env=clean_env(), timeout=600)
    tgz = sorted(pack_dir.glob("*.tgz"))
    ok = proc.returncode == 0 and len(tgz) == 1
    assertions.append(assertion(
        "npm_pack",
        ok,
        f"exit {proc.returncode}; tarball={[t.name for t in tgz]}"
        + ("" if ok else f"; stderr: {tail(proc.stderr)}"),
    ))
    return tgz[0] if ok else None


def _install_js_offline(tgz, workdir, assertions):
    """Install the tarball with npm while the registry is unreachable."""
    npm = npm_cmd()
    if npm is None:
        assertions.append(skipped("npm_install_tarball_offline", "npm is not on PATH"))
        return None
    app = workdir / "app"
    app.mkdir()
    (app / "package.json").write_text('{"private": true}', encoding="utf-8")
    env = clean_env(
        npm_config_registry=UNREACHABLE_REGISTRY,
        npm_config_offline="true",
        npm_config_cache=str(workdir / "npm-cache"),
        npm_config_audit="false",
        npm_config_fund="false",
    )
    proc = run(npm + ["install", str(tgz), "--no-audit", "--no-fund", "--ignore-scripts", "--offline"], cwd=app, env=env, timeout=600)
    installed = app / "node_modules" / "vantadb"
    ok = proc.returncode == 0 and installed.exists()
    assertions.append(assertion(
        "npm_install_tarball_offline",
        ok,
        f"exit {proc.returncode}; registry={UNREACHABLE_REGISTRY} (must stay unreachable)"
        + ("" if ok else f"; stderr: {tail(proc.stderr)}"),
    ))
    return app if ok else None


def _run_js_quickstart(app, script_name, source, assertions, details):
    """Run a quickstart .mjs against the installed tarball."""
    script = app / script_name
    script.write_text(source, encoding="utf-8")
    proc = run(["node", str(script)], cwd=app, env=clean_env())
    result = last_json_line(proc.stdout)
    ok = proc.returncode == 0 and result is not None
    assertions.append(assertion(
        f"{script_name}_roundtrip",
        ok,
        f"exit {proc.returncode}; put/get/search/forget(certified)/absent"
        + ("" if ok else f"; stderr: {tail(proc.stderr)}"),
    ))
    if ok:
        details["module"] = result.get("module")
        details["cert_sha256"] = result.get("cert_sha256")
        details["hits_count"] = result.get("hits_count")


def verify_js_channel(channel_id, workdir, quickstart, script_name, backend_label):
    """Canal 2/3 - one packed tarball, one backend, installed offline."""
    start = time.perf_counter()
    workdir.mkdir(parents=True, exist_ok=True)
    assertions, details = [], {}
    ts_copy = _copy_ts_package(workdir, assertions)
    tgz = _pack_js_package(ts_copy, workdir, assertions) if ts_copy else None
    app = _install_js_offline(tgz, workdir, assertions) if tgz else None
    if app:
        _run_js_quickstart(app, script_name, quickstart, assertions, details)
    return channel(
        channel_id,
        f"Canal {channel_id} - {backend_label} from the packed npm tarball",
        "npm pack of vantadb/ts -> tarball installed with npm (registry unreachable)",
        assertions,
        details,
        duration_ms=(time.perf_counter() - start) * 1000,
    )


# ---------------------------------------------------------------------------
# Canal 4 - CLI installers + local vanta-cli
# ---------------------------------------------------------------------------

def _installer_assertions(tmp_dir, assertions):
    """Parse-check install.ps1/install.sh with -DryRun (no download happens).

    ponytail: dry-run only - proving the release URL, the download and the
    sha256 needs the network and lives in verify-release.ps1 -Smoke, the
    post-release gate. This channel certifies that the installer chain parses.
    """
    ps1_path = REPO_ROOT / "scripts" / "install.ps1"
    temp_ps1 = tmp_dir / "install.ps1"
    content = ps1_path.read_bytes()
    if not content.startswith(b"\xef\xbb\xbf"):
        content = b"\xef\xbb\xbf" + content
    temp_ps1.write_bytes(content)
    ps_bin = shutil.which("pwsh") or shutil.which("powershell")

    if not ps_bin:
        assertions.append(skipped("install_ps1_dry_run_chain_parse", "neither pwsh nor powershell on PATH"))
    else:
        proc = run([ps_bin, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(temp_ps1), "-DryRun"], env=clean_env(), timeout=180)
        ok = proc.returncode == 0 and "[dry-run] chain OK" in proc.stdout
        assertions.append(assertion(
            "install_ps1_dry_run_chain_parse",
            ok,
            f"exit {proc.returncode}; dry-run chain parsed, no download performed"
            + ("" if ok else f"; stderr: {tail(proc.stderr)}"),
        ))
        proc = run([ps_bin, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(temp_ps1),
                    "-DryRun", "-NoWizard", "-Version", "v0.9.0"], env=clean_env(), timeout=180)
        ok = proc.returncode == 0 and "pinned tag v0.9.0" in proc.stdout and "[dry-run] chain OK" in proc.stdout
        assertions.append(assertion(
            "install_ps1_pinned_version_dry_run",
            ok,
            f"exit {proc.returncode}; pinned tag parsed, no download performed",
        ))

    sh_bin = _find_sh()
    if not sh_bin:
        assertions.append(skipped("install_sh_dry_run_chain_parse", "no POSIX sh on this host"))
    else:
        proc = run([sh_bin, REPO_ROOT / "scripts" / "install.sh", "--dry-run"], env=clean_env(), timeout=180)
        ok = proc.returncode == 0 and "[dry-run] chain OK" in proc.stdout
        assertions.append(assertion(
            "install_sh_dry_run_chain_parse",
            ok,
            f"exit {proc.returncode}; dry-run chain parsed via {pathlib.Path(sh_bin).name}",
        ))


def _find_sh():
    """Locate a usable POSIX sh (Git Bash on Windows, never the WSL stub)."""
    if IS_WINDOWS:
        for candidate in (
            pathlib.Path("C:/Program Files/Git/bin/sh.exe"),
            pathlib.Path("C:/Program Files/Git/usr/bin/sh.exe"),
            pathlib.Path("C:/Program Files/Git/bin/bash.exe"),
        ):
            if candidate.exists():
                return str(candidate)
    found = shutil.which("sh") or shutil.which("bash")
    if found and "System32" not in found:
        return found
    return None


def _cli_binary():
    """First existing vanta-cli build artifact."""
    candidates = [
        REPO_ROOT / "target" / "release" / f"vanta-cli{EXE}",
        REPO_ROOT / "target" / "debug" / f"vanta-cli{EXE}",
    ]
    return next((path for path in candidates if path.exists()), None)


def _cli_assertions(tmp_dir, assertions):
    """Exercise the local vanta-cli binary (build artifact, not an install)."""
    cli_bin = _cli_binary()
    if not cli_bin:
        assertions.append(skipped(
            "vanta_cli_binary",
            "no target/{release,debug}/vanta-cli; build it with `cargo build -p vantadb --features cli --bin vanta-cli`",
        ))
        return
    proc = run([cli_bin, "--version"], timeout=180)
    ok = proc.returncode == 0 and "vanta-cli" in proc.stdout
    assertions.append(assertion("vanta_cli_version", ok, proc.stdout.strip() or tail(proc.stderr)))
    db_dir = tmp_dir / "cli_db"
    proc_put = run([cli_bin, "--db", db_dir, "put", "--namespace", "dx10", "--key", "k1", "--payload", "CLI install payload"], timeout=180)
    proc_get = run([cli_bin, "--db", db_dir, "get", "--namespace", "dx10", "--key", "k1"], timeout=180)
    proc_count = run([cli_bin, "--db", db_dir, "count", "--namespace", "dx10"], timeout=180)
    ok = (
        proc_put.returncode == 0
        and proc_get.returncode == 0
        and "CLI install payload" in proc_get.stdout
        and proc_count.returncode == 0
        and "1 record" in proc_count.stdout
    )
    assertions.append(assertion("vanta_cli_crud_ops", ok, "put/get/count on a clean database"))


def verify_channel_4_cli(workdir):
    """Canal 4 - installer dry-run + local CLI smoke (no registry, no download)."""
    start = time.perf_counter()
    workdir.mkdir(parents=True, exist_ok=True)
    assertions = []
    _installer_assertions(workdir, assertions)
    _cli_assertions(workdir, assertions)
    return channel(
        4,
        "Canal 4 - CLI installers (dry-run) + local vanta-cli",
        "install.ps1/install.sh -DryRun + target/ build artifact (no download)",
        assertions,
        {},
        duration_ms=(time.perf_counter() - start) * 1000,
    )


# ---------------------------------------------------------------------------
# Canal 5 - MCP server (local build artifact)
# ---------------------------------------------------------------------------

def _server_binary():
    """First existing vantadb-server build artifact."""
    candidates = [
        REPO_ROOT / "target" / "release" / f"vantadb-server{EXE}",
        REPO_ROOT / "target" / "debug" / f"vantadb-server{EXE}",
    ]
    return next((path for path in candidates if path.exists()), None)


def _mcp_roundtrip(server_bin, tmp_dir, assertions, details):
    """Drive the MCP JSON-RPC session against the local server binary.

    The server answers concurrently and out of order, and the data calls
    depend on each other (put before search before forget), so requests are
    sent one at a time and each response is awaited by id with a timeout.
    """
    env = clean_env(
        VANTADB_STORAGE_PATH=str(tmp_dir / "mcp_db"),
        VANTADB_MCP_PROFILE="brain",
        VANTADB_QUIET="1",
    )
    # stderr goes to a file, never an unread PIPE: a full pipe buffer blocks
    # the server mid-request and the certification hangs with no output.
    stderr_path = tmp_dir / "mcp_stderr.log"
    with open(stderr_path, "w", encoding="utf-8", errors="replace") as stderr_file:
        proc = subprocess.Popen(
            [str(server_bin), "--mcp"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=stderr_file,
            env=env,
            text=True,
            encoding="utf-8",
            errors="replace",
            bufsize=1,
        )
        reader = LineReader(proc.stdout)

        def call(request_id, method, params):
            message = {"jsonrpc": "2.0", "id": request_id, "method": method, "params": params}
            try:
                proc.stdin.write(json.dumps(message) + "\n")
                proc.stdin.flush()
            except OSError:
                return None
            deadline = time.monotonic() + MCP_STEP_TIMEOUT_S
            while True:
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    return None
                line = reader.readline(remaining)
                if line is None:
                    return None
                line = line.strip()
                if not line.startswith("{"):
                    continue
                try:
                    response = json.loads(line)
                except json.JSONDecodeError:
                    continue
                if response.get("id") == request_id:
                    return response

        try:
            _mcp_session(call, proc, assertions, details)
        finally:
            try:
                proc.stdin.close()
            except OSError:
                pass
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()


def _mcp_session(call, proc, assertions, details):
    """Send the MCP requests in order and assert on each response."""
    resp = call(1, "initialize", {
        "protocolVersion": "2025-06-18",
        "capabilities": {},
        "clientInfo": {"name": "dx10_verifier", "version": "1.0"},
    })
    proto_ver = (resp or {}).get("result", {}).get("protocolVersion")
    assertions.append(assertion("mcp_initialize", proto_ver == "2025-06-18", f"protocolVersion: {proto_ver}"))
    proc.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
    proc.stdin.flush()

    resp = call(2, "tools/list", {})
    tool_names = [tool["name"] for tool in (resp or {}).get("result", {}).get("tools", [])]
    required = ["memory_put", "memory_search", "memory_forget", "memory_dream"]
    has_required = all(name in tool_names for name in required)
    assertions.append(assertion(
        "mcp_tools_list_brain_profile",
        has_required,
        f"count: {len(tool_names)}, required tools present: {has_required}",
    ))
    details["tool_names"] = tool_names

    resp = call(3, "tools/call", {"name": "memory_put", "arguments": {
        "namespace": "dx10", "key": "m1", "payload": "MCP clean install test",
        "vector": [0.1, 0.2, 0.3, 0.4]}})
    put = (resp or {}).get("result", {}).get("structuredContent") or {}
    assertions.append(assertion(
        "mcp_memory_put",
        put.get("key") == "m1" and (resp or {}).get("error") is None,
        f"Stored key m1 (confidence: {put.get('confidence')})",
    ))

    # An explicit query_vector keeps the search deterministic and offline:
    # with text only, the server tries to embed the query and blocks on the
    # (absent) provider before falling back to keyword.
    resp = call(4, "tools/call", {"name": "memory_search", "arguments": {
        "namespace": "dx10", "query_vector": [0.1, 0.2, 0.3, 0.4], "text_query": "clean install"}})
    search = (resp or {}).get("result", {}).get("structuredContent") or {}
    hits = search.get("hits", [])
    assertions.append(assertion("mcp_memory_search", len(hits) >= 1, f"Found {len(hits)} hit(s)"))

    resp = call(5, "tools/call", {"name": "memory_forget", "arguments": {
        "namespace": "dx10", "target": {"type": "Key", "key": "m1"}, "mode": "certified"}})
    forget = (resp or {}).get("result", {}).get("structuredContent") or {}
    certs = forget.get("certificates", [])
    cert_sha = certs[0].get("integrity", {}).get("sha256") if certs else None
    ok = bool(certs) and bool(cert_sha) and len(cert_sha) == 64
    assertions.append(assertion("mcp_memory_forget_certified", ok, f"Purge certificate SHA: {cert_sha}"))
    details["cert_sha256"] = cert_sha


def verify_channel_5_mcp(workdir):
    """Canal 5 - MCP profile brain against the local server build."""
    start = time.perf_counter()
    workdir.mkdir(parents=True, exist_ok=True)
    assertions, details = [], {}
    server_bin = _server_binary()
    if not server_bin:
        assertions.append(skipped(
            "server_binary",
            "no target/{release,debug}/vantadb-server; build it with `cargo build -p vantadb-server`",
        ))
    else:
        details["server_binary"] = str(server_bin.relative_to(REPO_ROOT))
        _mcp_roundtrip(server_bin, workdir, assertions, details)
    return channel(
        5,
        "Canal 5 - MCP server (profile brain) from the local build",
        "target/ build artifact of vantadb-server (no install)",
        assertions,
        details,
        duration_ms=(time.perf_counter() - start) * 1000,
    )


# ---------------------------------------------------------------------------
# Entry point
# ---------------------------------------------------------------------------

def get_system_metadata():
    """Collect host environment and runtime metadata."""
    node_ver = "unknown"
    proc = run(["node", "--version"], timeout=30)
    if proc.returncode == 0:
        node_ver = proc.stdout.strip()
    return {
        "platform": platform.platform(),
        "system": platform.system(),
        "machine": platform.machine(),
        "python_version": platform.python_version(),
        "python_executable": sys.executable,
        "node_version": node_ver,
        "repo_root": str(REPO_ROOT),
    }


CHANNELS = {
    1: ("Canal 1 - Python SDK", verify_channel_1_python),
    2: ("Canal 2 - TS/WASM SDK", lambda workdir: verify_js_channel(
        2, workdir, WASM_QUICKSTART, "verify_wasm.mjs", "TypeScript/WASM SDK (wasm backend)")),
    3: ("Canal 3 - Node native SDK", lambda workdir: verify_js_channel(
        3, workdir, NATIVE_QUICKSTART, "verify_native.mjs", "Node native SDK (native backend)")),
    4: ("Canal 4 - CLI installers + vanta-cli", verify_channel_4_cli),
    5: ("Canal 5 - MCP server", verify_channel_5_mcp),
}


def parse_args(argv):
    """CLI of the certification script."""
    parser = argparse.ArgumentParser(description="DX-10 offline clean-install certification")
    parser.add_argument(
        "--only",
        help="comma-separated channel ids to run (default: all), e.g. --only 1,2",
    )
    parser.add_argument(
        "--report",
        help=f"report path (default: docs/dev/reviews/<today>-{DEFAULT_REPORT_NAME})",
    )
    parser.add_argument(
        "--keep",
        action="store_true",
        help="keep the temporary working directories for inspection",
    )
    return parser.parse_args(argv)


def selected_channels(only):
    """Channel ids requested by --only (all when omitted)."""
    if not only:
        return sorted(CHANNELS)
    ids = set()
    for token in only.split(","):
        token = token.strip()
        if not token:
            continue
        try:
            channel_id = int(token)
        except ValueError:
            raise SystemExit(f"invalid channel id: {token!r} (valid: {sorted(CHANNELS)})")
        if channel_id not in CHANNELS:
            raise SystemExit(f"unknown channel id: {channel_id} (valid: {sorted(CHANNELS)})")
        ids.add(channel_id)
    return sorted(ids)


def summarize(channels, total_duration_ms):
    """Aggregate the per-channel statuses into the report summary."""
    passed = sum(1 for item in channels if item["status"] == "PASS")
    failed = sum(1 for item in channels if item["status"] == "FAIL")
    degraded = sum(1 for item in channels if item["status"] == "DEGRADED")
    if failed:
        overall, exit_code = "FAIL", 1
    elif degraded:
        overall, exit_code = "DEGRADED", 2
    else:
        overall, exit_code = "PASS", 0
    return {
        "total_channels": len(channels),
        "passed_channels": passed,
        "failed_channels": failed,
        "degraded_channels": degraded,
        "overall_status": overall,
        "registry_installs": 0,
        "total_duration_ms": total_duration_ms,
    }, exit_code


def certification_scope():
    """What this script certifies and what it explicitly does not."""
    return {
        "registry_installs": False,
        "network_required": False,
        "certifies": [
            "Python SDK wheel built locally, installed in a clean venv with --no-index",
            "npm tarball packed locally, installed with npm while the registry is unreachable",
            "CLI installer dry-run chain parse + local vanta-cli smoke",
            "MCP profile brain against the local server build",
        ],
        "does_not_certify": [
            "installation FROM public registries (PyPI / npm / crates.io)",
            "release asset download and checksum validation",
        ],
        "post_release": {
            "registry_liveness_and_assets": "pwsh scripts/verify-release.ps1 -Tag v<version> -Smoke",
            "clean_machine_registry_install": "PUBLISH.md Post-release verification 2 (manual: pip/npm install from PyPI/npm on a clean machine)",
        },
    }


def print_summary(channels, summary):
    """Human-readable report of the run."""
    print("=" * 80)
    print(f" RESUMEN DX-10 (offline): {summary['passed_channels']}/{summary['total_channels']} canales PASS "
          f"({summary['overall_status']})")
    print(f" Instalaciones desde registro: {summary['registry_installs']} "
          f"(post-release: -Smoke verifica liveness; la instalación real es el clean-machine smoke manual de PUBLISH.md)")
    print(f" Tiempo total: {summary['total_duration_ms']} ms")
    print("=" * 80)
    for item in channels:
        print(f"  [{item['status']}] {item['name']} ({item['duration_ms']} ms)")
        for check in item["assertions"]:
            mark = "SKIP" if check.get("skipped") else ("+" if check["passed"] else "-")
            print(f"      {mark} {check['name']}: {check['detail']}")


def main(argv=None):
    """Run the selected channels, write the report and return the exit code."""
    args = parse_args(argv)
    start_time = datetime.datetime.now(datetime.timezone.utc)
    started = time.perf_counter()
    channel_ids = selected_channels(args.only)

    print("=" * 80)
    print(" VantaDB DX-10: certificacion OFFLINE de artefactos (sin registro publico)")
    print(f" Timestamp: {start_time.isoformat()}")
    print(f" Canales: {channel_ids}")
    print("=" * 80)

    metadata = get_system_metadata()
    print(f"Platform: {metadata['platform']}")
    print(f"Python:   {metadata['python_version']} ({metadata['python_executable']})")
    print(f"Node:     {metadata['node_version']}")
    print("-" * 80)

    temp_root = pathlib.Path(tempfile.mkdtemp(prefix="dx10_offline_"))
    channels = []
    try:
        for channel_id in channel_ids:
            label = CHANNELS[channel_id][0]
            print(f"[{channel_id}] Verificando {label}...")
            result = CHANNELS[channel_id][1](temp_root / f"channel_{channel_id}")
            channels.append(result)
            print(f"      -> {result['status']} ({result['duration_ms']} ms)")
    finally:
        if args.keep:
            print(f"Kept temporary directory: {temp_root}")
        else:
            shutil.rmtree(temp_root, ignore_errors=True)

    total_duration_ms = round((time.perf_counter() - started) * 1000, 2)
    summary, exit_code = summarize(channels, total_duration_ms)
    print_summary(channels, summary)

    report = {
        "benchmark": "DX-10 Clean Installs End-to-End Verification (offline artifacts)",
        "timestamp": start_time.isoformat(),
        "system": metadata,
        "scope": certification_scope(),
        "summary": summary,
        "channels": channels,
    }
    report_path = pathlib.Path(args.report) if args.report else (
        REPO_ROOT / "docs" / "dev" / "reviews" / f"{start_time.date().isoformat()}-{DEFAULT_REPORT_NAME}"
    )
    report_path.parent.mkdir(parents=True, exist_ok=True)
    report_path.write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding="utf-8")
    print("-" * 80)
    print(f" Reporte generado en: {report_path}")
    print("=" * 80)
    return exit_code


if __name__ == "__main__":
    sys.exit(main())
