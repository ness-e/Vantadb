#!/bin/sh
# Offline behavioral test of git/post-commit (MGR-22, FIND-299).
# Usage: sh skills/vantadb-mcp/assets/hooks/tests/test-git-hook.sh
# Creates a throwaway git repo and a stub `vanta-cli`: no server, no network.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
hook="$here/../git/post-commit"
[ -f "$hook" ] || {
    echo "FAIL missing $hook"
    exit 1
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail=0
ok() { echo "PASS $1"; }
bad() {
    echo "FAIL $1 -- $2"
    fail=1
}
calls() { tr -d ' ' <"$tmp/calls.log" 2>/dev/null | wc -l; }

# Stub CLI: records its argv, always succeeds.
bin="$tmp/bin"
mkdir -p "$bin"
log="$tmp/calls.log"
cat >"$bin/vanta-cli" <<EOF
#!/bin/sh
printf '%s\n' "\$*" >>"$log"
EOF
chmod +x "$bin/vanta-cli"

repo="$tmp/repo"
git init -q "$repo" || {
    echo "FAIL git init"
    exit 1
}
cd "$repo" || exit 1
git config user.email t@example.com
git config user.name t
cp "$hook" .git/hooks/post-commit
chmod +x .git/hooks/post-commit

export PATH="$bin:$PATH"
export VANTADB_DB_PATH="$tmp/db"

git commit -q --allow-empty -m one
n="$(calls)"
[ "$n" -eq 1 ] && ok "one call per commit" || bad "one call per commit" "got $n"
grep -q "code_watch" "$log" 2>/dev/null && ok "calls code_watch" || bad "calls code_watch" "$(cat "$log" 2>/dev/null)"
grep -q '"sync":true' "$log" 2>/dev/null && ok "sync:true" || bad "sync:true" "$(cat "$log" 2>/dev/null)"

# Same HEAD re-run: debounced by the stamp.
sh .git/hooks/post-commit
n="$(calls)"
[ "$n" -eq 1 ] && ok "debounced on same HEAD" || bad "debounced on same HEAD" "got $n"

# New commit: new HEAD, runs again.
git commit -q --allow-empty -m two
n="$(calls)"
[ "$n" -eq 2 ] && ok "runs on new HEAD" || bad "runs on new HEAD" "got $n"

# No DB path: clean no-op.
VANTADB_DB_PATH= sh .git/hooks/post-commit
n="$(calls)"
[ "$n" -eq 2 ] && ok "no-op without DB path" || bad "no-op without DB path" "got $n"

echo "----"
if [ "$fail" -eq 0 ]; then
    echo "ALL PASS"
    exit 0
fi
echo "FAILURES"
exit 1
