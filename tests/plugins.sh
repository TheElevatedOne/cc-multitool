#!/bin/sh
# Lets Claude Code check the plugins of the catalogue and run their tests, in copies: it writes types beside what it loads.
#   tests/plugins.sh [name...]
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/home"
HOME=$work/home
export HOME
[ $# -gt 0 ] || set -- $(ls catalog/marketplace/plugins)
failed=
for name; do
  cp -R "catalog/marketplace/plugins/$name" "$work/$name"
  claude plugin validate "$work/$name" >"$work/$name.txt" 2>&1 || { failed="$failed $name"; grep -A3 'rror' "$work/$name.txt"; }
  if [ -f "tests/plugins/$name.test.ts" ]; then
    cp "tests/plugins/$name.test.ts" "$work/$name/hooks/"
    (cd "$work" && claude plugin test "$work/$name") >"$work/$name.test" 2>&1 || { failed="$failed $name"; cat "$work/$name.test"; }
    tail -n 1 "$work/$name.test" | sed "s/^/$name: /"
  else
    echo "$name: valid"
  fi
done
[ -z "$failed" ] || { echo "failed:$failed" >&2; exit 1; }
