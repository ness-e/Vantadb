#!/bin/sh
set -e

# VantaDB installer for Linux and macOS.
# Downloads the release tarball and extracts vanta-cli to ~/.vanta/bin.
#
# One-liner (no clone, no rustup):
#   curl -fsSL https://raw.githubusercontent.com/ness-e/Vantadb/main/scripts/install.sh | sh
# Flags: --dry-run (simulate, no effects) --no-wizard (suppress the embeddings note)
#        --wizard-non-interactive / --modules <csv> (accepted, NOT applied: see below)
#        --help
# Embeddings: the interactive setup wizard (scripts/setup-embeddings.ps1) is NOT
# part of any tagged release — it only exists in the repository — so this
# installer no longer downloads it. It prints the two commands that do work.
# Trust: TLS required + official repo URL + sha256 of the payload verified
# in-script (fail-closed: aborts if the .sha256 asset is missing or mismatches).
# To verify manually, download the file and compare against the
# published .sha256 asset before piping to sh.

INSTALL_DIR="$HOME/.vanta/bin"
BINARY_NAME="vanta-cli"

DRY_RUN=0
WITH_WIZARD=1
WIZARD_NONINTERACTIVE=0
MODULES=""

while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) DRY_RUN=1 ;;
    --no-wizard) WITH_WIZARD=0 ;;
    --wizard-non-interactive) WIZARD_NONINTERACTIVE=1 ;;
    --modules)
      MODULES="$2"
      if [ -z "$MODULES" ]; then echo "❌ --modules needs a value (csv, e.g. mcp,embeddings)"; exit 1; fi
      shift
      ;;
    --modules=*)
      MODULES="${1#--modules=}"
      if [ -z "$MODULES" ]; then echo "❌ --modules= needs a value (csv, e.g. mcp,embeddings)"; exit 1; fi
      ;;
    --help|-h)
      echo "Usage: install.sh [--dry-run] [--no-wizard] [--wizard-non-interactive] [--modules <csv>]"
      echo "  --dry-run: print what the installer would do, no changes or network"
      echo "  --no-wizard: do not print the embeddings setup note"
      echo "  --wizard-non-interactive, --modules <csv>: accepted for compatibility but"
      echo "                   NOT applied — the wizard is not shipped in release assets"
      exit 0
      ;;
    *)
      echo "❌ Unknown option: $1 (see --help)"
      exit 1
      ;;
  esac
  shift
done

# Trust boundary: --modules is user input that flows into the wizard argv;
# validate the csv shape (ids only) before any expansion (no glob/split surprises).
if [ -n "$MODULES" ]; then
  case "$MODULES" in
    *[!A-Za-z,]* | [!A-Za-z]*)
      echo "❌ --modules: invalid value '$MODULES' (csv of ids: engine,mcp,server,proxy,desktop,embeddings,providers)"
      exit 1
      ;;
  esac
fi

# --- Dry-run (FIND-105 AC(a)): simulate the install, no effects ---
# Runs before OS detection so it works on any machine (incl. CI/Windows).
if [ "$DRY_RUN" = "1" ]; then
  echo "[dry-run] install.sh --dry-run: no changes, no network."
  echo "[dry-run] would: detect target (\$(uname -s)/\$(uname -m)) + fetch latest tag (api.github.com/repos/ness-e/Vantadb/releases/latest)"
  echo "[dry-run] would: download vantadb-<target>.tar.gz + .sha256, verify checksum"
  echo "[dry-run] would: backup $INSTALL_DIR/$BINARY_NAME (.bak-<stamp>) + install"
  if [ "$WITH_WIZARD" = "1" ]; then
    echo "[dry-run] note: embeddings wizard is not a release asset — the installer prints the"
    echo "[dry-run]       manual commands (clone + pwsh scripts/setup-embeddings.ps1) instead"
    if [ -n "$MODULES" ]; then echo "[dry-run] note: --modules '$MODULES' would NOT be applied"; fi
  else
    echo "[dry-run] note: embeddings note suppressed (--no-wizard)"
    if [ -n "$MODULES" ]; then echo "[dry-run] note: --modules '$MODULES' ignored (--no-wizard)"; fi
  fi
  echo "[dry-run] chain OK: installer -> vanta-cli (simulated, exit 0)"
  exit 0
fi

# Detect OS and architecture (Rust triple)
OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
ARCH="$(uname -m)"

case "$ARCH" in
  x86_64|amd64)
    ARCH_NORM="x86_64"
    ;;
  aarch64|arm64)
    ARCH_NORM="aarch64"
    ;;
  *)
    echo "❌ Unsupported architecture: $ARCH"
    echo "Supported: x86_64 (amd64), aarch64 (arm64)"
    exit 1
    ;;
esac

case "$OS" in
  linux*)
    TARGET="$ARCH_NORM-unknown-linux-gnu"
    ;;
  darwin*)
    TARGET="$ARCH_NORM-apple-darwin"
    ;;
  *)
    echo "❌ Unsupported OS: $OS"
    echo "Supported: linux, darwin (macOS)"
    exit 1
    ;;
esac

# Fetch the latest release tag from GitHub API
echo "🔍 Fetching latest VantaDB release version..."
LATEST_RELEASE=$(curl -sL --ssl-reqd https://api.github.com/repos/ness-e/Vantadb/releases/latest | grep '"tag_name":' | sed -E 's/.*"([^"]+)".*/\1/')

if [ -z "$LATEST_RELEASE" ]; then
  echo "❌ Could not fetch latest release version from GitHub API."
  echo "Visit https://github.com/ness-e/Vantadb/releases"
  exit 1
fi

TARBALL="vantadb-$TARGET.tar.gz"
DOWNLOAD_URL="https://github.com/ness-e/Vantadb/releases/download/$LATEST_RELEASE/$TARBALL"
CHECKSUM_URL="$DOWNLOAD_URL.sha256"

echo "📥 Downloading VantaDB CLI ($LATEST_RELEASE) for $TARGET..."
mkdir -p "$INSTALL_DIR"

TMPDIR=$(mktemp -d)
if ! curl -L -f --ssl-reqd -o "$TMPDIR/$TARBALL" "$DOWNLOAD_URL"; then
  echo "❌ Failed to download $DOWNLOAD_URL"
  rm -rf "$TMPDIR"
  exit 1
fi

# Verify checksum (portable: macOS ships `shasum`, not GNU `sha256sum`;
# fail-closed when neither exists — never skip verification silently).
if EXPECTED_RAW=$(curl -sLf --ssl-reqd "$CHECKSUM_URL" 2>/dev/null); then
  # Release .sha256 assets use `sha256sum` output format ("<hash>  <file>");
  # compare hashes only (strip filename + stray CR).
  EXPECTED_HASH=$(printf '%s' "$EXPECTED_RAW" | cut -d' ' -f1 | tr -d '\r')
  if command -v sha256sum >/dev/null 2>&1; then
    COMPUTED_HASH=$(sha256sum "$TMPDIR/$TARBALL" | cut -d' ' -f1)
  elif command -v shasum >/dev/null 2>&1; then
    COMPUTED_HASH=$(shasum -a 256 "$TMPDIR/$TARBALL" | cut -d' ' -f1)
  else
    echo "❌ Neither sha256sum nor shasum found — cannot verify checksum (fail-closed)"
    rm -rf "$TMPDIR"
    exit 1
  fi
  if [ "$EXPECTED_HASH" != "$COMPUTED_HASH" ]; then
    echo "❌ Checksum mismatch!"
    rm -rf "$TMPDIR"
    exit 1
  fi
  echo "✅ Checksum verified"
else
  # FIND-641: fail-closed — a release asset without a published .sha256 cannot
  # be installed by this installer. Verify manually against the release page.
  echo "❌ No checksum file at $CHECKSUM_URL — aborting (fail-closed)"
  echo "   The release must publish $TARBALL.sha256; refusing to install an unverifiable binary."
  rm -rf "$TMPDIR"
  exit 1
fi

# Extract binaries from tarball (vanta-cli and optional vantadb-server)
tar xzf "$TMPDIR/$TARBALL" -C "$TMPDIR"

for BIN in "$BINARY_NAME" "vantadb-server"; do
  if [ -f "$TMPDIR/$BIN" ]; then
    if [ -f "$INSTALL_DIR/$BIN" ]; then
      STAMP=$(date +%Y%m%d-%H%M%S)
      cp "$INSTALL_DIR/$BIN" "$INSTALL_DIR/$BIN.bak-$STAMP"
      echo "💾 Backed up previous binary to $BIN.bak-$STAMP"
    fi
    cp "$TMPDIR/$BIN" "$INSTALL_DIR/$BIN"
    chmod +x "$INSTALL_DIR/$BIN"
    echo "✨ Installed $BIN to $INSTALL_DIR/$BIN"
  fi
done

# --- Embeddings setup ---
# There is no wizard in the release assets. `scripts/setup-embeddings.ps1` lives
# only in the repository (it is not in any tag), so the previous
# `curl raw…/$LATEST_RELEASE/scripts/setup-embeddings.ps1` was a guaranteed 404
# that this script reported as "⚠️ Wizard did not run" — after telling the user
# to run a file they never received. Release the claim, not the 404.
if [ "$WITH_WIZARD" = "0" ]; then
  echo ""
  echo "⏭️  Embeddings setup note suppressed (--no-wizard)."
else
  echo ""
  echo "📎 Embeddings (optional) are not bundled with release $LATEST_RELEASE:"
  echo "   the setup wizard ships in the repository only, never as a release asset."
  echo "   To configure them, from a clone:"
  echo "     git clone https://github.com/ness-e/Vantadb && cd Vantadb"
  echo "     pwsh scripts/setup-embeddings.ps1 -NonInteractive"
  echo "   The CLI and server work without it. Vector search needs vectors: pass them"
  echo "   explicitly (vanta-cli put --vector …) or configure an embedding provider."
  if [ -n "$MODULES" ]; then
    echo "   (--modules '$MODULES' needs the wizard: NOT applied)"
  fi
  if [ "$WIZARD_NONINTERACTIVE" = "1" ]; then
    echo "   (-NonInteractive is a wizard flag: nothing here to apply it to)"
  fi
fi
rm -rf "$TMPDIR"

# --- Environment persistence (FIND-384) ---
add_to_profile() {
  PROFILE_FILE="$1"
  if [ -f "$PROFILE_FILE" ] || [ "$2" = "force" ]; then
    if ! grep -q "# >>> vantadb initialize >>>" "$PROFILE_FILE" 2>/dev/null; then
      cat << 'EOF' >> "$PROFILE_FILE"

# >>> vantadb initialize >>>
export PATH="$HOME/.vanta/bin:$PATH"
export VANTADB_HOME="$HOME/.vanta"
# <<< vantadb initialize <<<
EOF
      echo "✅ Added VantaDB to $PROFILE_FILE"
    else
      echo "ℹ️ VantaDB configuration already present in $PROFILE_FILE"
    fi
  fi
}

# Apply to common shells
add_to_profile "$HOME/.bashrc" "optional"
add_to_profile "$HOME/.zshrc" "optional"
if [ ! -f "$HOME/.bashrc" ] && [ ! -f "$HOME/.zshrc" ]; then
  add_to_profile "$HOME/.profile" "force"
fi

# --- Local telemetry (DEF-08 §6): local-only JSONL, never network. ---
# Opt-out with DO_NOT_TRACK=1 or VANTADB_TELEMETRY=0. Best-effort: never fails
# the install. Delete the log with: rm ~/.vantadb/telemetry-events.jsonl
# The subshell body keeps its variables out of the caller and contains errexit.
emit_install_completed() (
  case "$(printf '%s' "${DO_NOT_TRACK:-}" | tr '[:upper:]' '[:lower:]' | tr -d '[:space:]')" in
    1|true) return 0 ;;
  esac
  case "$(printf '%s' "${VANTADB_TELEMETRY:-}" | tr '[:upper:]' '[:lower:]' | tr -d '[:space:]')" in
    0|false) return 0 ;;
  esac
  [ -n "$HOME" ] || return 0
  # Closed field set only: validated version, mapped os, detected arch, fixed channel.
  if printf '%s' "$LATEST_RELEASE" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+$'; then
    VER="${LATEST_RELEASE#v}"
  else
    VER="unknown"
  fi
  case "$OS" in
    darwin*) EVENT_OS="macos" ;;
    linux*) EVENT_OS="linux" ;;
    *) EVENT_OS="unknown" ;;
  esac
  LOG="$HOME/.vantadb/telemetry-events.jsonl"
  mkdir -p "$HOME/.vantadb" 2>/dev/null || return 0
  if [ -f "$LOG" ] && [ "$(wc -c < "$LOG")" -ge 1048576 ]; then return 0; fi
  printf '%s\n' '{"schema_version":"1.0.0","event":"install_completed","version":"'"$VER"'","os":"'"$EVENT_OS"'","arch":"'"$ARCH_NORM"'","channel":"one-liner"}' >> "$LOG" 2>/dev/null || return 0
  echo "Local install log: $LOG (never sent; opt out with DO_NOT_TRACK=1; delete: rm $LOG)"
  return 0
)
emit_install_completed || true

echo ""
echo "💡 To use it immediately in this shell:"
echo "   export PATH=\"$INSTALL_DIR:\$PATH\""
echo "   export VANTADB_HOME=\"\$HOME/.vanta\""
echo ""
echo "Restart your terminal session or run: source ~/.bashrc (or ~/.zshrc) to reload."

