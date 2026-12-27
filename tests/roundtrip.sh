#!/bin/sh
# Installs into home directories of its own, switches things on and off, adds and changes files, updates, restores and
# uninstalls, and checks that a home is afterwards what it was before. The real home is not touched; tests/stand-ins.py
# plays Claude Code and GitHub.
#
#   tests/roundtrip.sh [path/to/cc-multitool]
#
# Needs python3 (3.10 or newer). The programs (CC Manager, cc-hw) are tried only where there is a download and they are
# not installed already.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
bin=${1:-target/release/cc-multitool}
case $bin in /* | ?:*) ;; *) bin=$PWD/$bin ;; esac
# The real path: on macOS the temporary directory is reached through a link.
dir=$(cd "$(mktemp -d)" && pwd -P)
server=
trap '[ -z "$server" ] || kill "$server" 2>/dev/null || true; rm -rf "$dir"' EXIT

windows=
case $(uname -s) in MINGW* | MSYS* | CYGWIN*) windows=1 ;; esac
python=$(command -v python3 || command -v python)
unset XDG_CONFIG_HOME XDG_STATE_HOME XDG_DATA_HOME XDG_CACHE_HOME CLAUDE_CONFIG_DIR APPDATA LOCALAPPDATA OVERRIDE \
  CLAUDE_PROJECT_DIR 2>/dev/null || true

checks=0
fail() {
  echo "FAILED: $*" >&2
  [ ! -f "$dir/out" ] || sed 's/^/    /' "$dir/out" >&2
  exit 1
}
ok() { checks=$((checks + 1)); }
# Runs the program; what it prints is in $dir/out.
cc() { "$bin" "$@" > "$dir/out" 2>&1 < /dev/null || fail "cc-multitool $* ended with an error"; ok; }
refuses() { ! "$bin" "$@" > "$dir/out" 2>&1 < /dev/null || fail "cc-multitool $* should have failed"; ok; }
has() { grep -qF -- "$2" "$1" || fail "$1 does not say: $2"; ok; }
hasnt() { ! grep -qF -- "$2" "$1" 2>/dev/null || fail "$1 says: $2"; ok; }
there() { [ -e "$1" ] || fail "$1 is missing"; ok; }
gone() { [ ! -e "$1" ] || fail "$1 is still there"; ok; }
# Every file with its checksum, and every directory.
picture() { (cd "$HOME" && find . -type d | sort && find . -type f | sort | while IFS= read -r f; do cksum "$f"; done); }
home() {
  HOME="$dir/$1"
  mkdir -p "$HOME"
  export HOME
  if [ -n "$windows" ]; then USERPROFILE=$(cygpath -w "$HOME") && export USERPROFILE; fi
}
same() {
  picture > "$dir/after"
  diff "$dir/before" "$dir/after" > "$dir/out" || fail "the home is not what it was before ($1)"
  ok
}
claude_d() { echo "$HOME/.claude/claude.d/$1.md"; }

# Claude Code, for the commands /info and /clean. A script cannot play it on Windows.
mkdir "$dir/fake"
if [ -z "$windows" ]; then
  printf '#!/bin/sh\nexec "%s" "%s/stand-ins.py" claude "$@"\n' "$python" "$here" > "$dir/fake/claude"
  printf '#!/bin/sh\necho "tmux 3.5a"\n' > "$dir/fake/tmux"
  chmod +x "$dir/fake/claude" "$dir/fake/tmux"
fi
PATH="$dir/fake:$PATH"
export PATH
# GitHub, for the programs.
mkdir "$dir/releases"
echo 1.0.0 > "$dir/releases/version"
"$python" "$here/stand-ins.py" releases "$dir/releases" &
server=$!
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do [ -e "$dir/releases/address" ] || sleep 0.2; done
CC_MULTITOOL_RELEASES=$(cat "$dir/releases/address")
export CC_MULTITOOL_RELEASES

echo "- every profile, into an empty home and out of it again"
for profile in recommended minimal theelevatedone empty; do
  home "empty-$profile"
  picture > "$dir/before"
  cc install --profile "$profile" --dry-run
  same "dry run"
  if [ -n "$windows" ]; then
    # Without Claude Code its commands cannot be added, everything else can.
    "$bin" install --profile "$profile" --yes > "$dir/out" 2>&1 || true
    "$bin" disable command/info command/clean --yes > "$dir/out" 2>&1 || true
  else
    cc install --profile "$profile" --yes
  fi
  cc doctor
  cc list --on
  cc install --profile "$profile" --yes
  has "$dir/out" "Nothing to do"
  cc uninstall --tools --purge --yes
  rm -f "$HOME/calls"
  same "$profile"
done

echo "- the installed program removes itself"
home itself
picture > "$dir/before"
cc install --profile minimal --yes
for own in "$HOME"/.local/bin/cc-multitool*; do
  "$own" uninstall --purge --yes > "$dir/out" 2>&1 < /dev/null || fail "uninstalling itself"
done
same "the program itself"

echo "- before Claude Code is installed"
home without
picture > "$dir/before"
alone() { (PATH="$dir/nothing" && export PATH && "$bin" "$@" > "$dir/out" 2>&1 < /dev/null) || fail "without Claude Code: $*"; ok; }
alone enable command/info command/clean --yes
has "$dir/out" "it adds /clean and /info"
alone list --on
has "$dir/out" "command/info"
alone enable command/info --yes
has "$dir/out" "Nothing to do"
if [ -z "$windows" ]; then
  cc update --yes
  has "$HOME/.claude/settings.json" "info@cc-multitool"
  cc update --yes
  has "$dir/out" "Nothing to do"
fi
cc uninstall --purge --yes
same "without Claude Code"

echo "- a home that is in use"
home used
mkdir -p "$HOME/.claude/skills/polish" "$HOME/projects/one"
printf '# My rules\n\n- Be nice.\n\n## Git\n- Sign commits.\n\n## Tests\n- Run them.' > "$HOME/.claude/CLAUDE.md"
printf '{\n  "model": "opus",\n  "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "true"}]}]},\n  "zeta": 1\n}' \
  > "$HOME/.claude/settings.json"
echo "mine" > "$HOME/.claude/skills/polish/SKILL.md"
picture > "$dir/before"
cc install --profile recommended --yes --set projects_dir=~/projects
has "$HOME/.claude/CLAUDE.md" "- Be nice."
has "$HOME/.claude/CLAUDE.md" "@claude.d/output/short-replies.md"
has "$HOME/.claude/settings.json" '"command": "true"'
has "$HOME/.claude/skills/polish/SKILL.md" "mine"

echo "- switching"
cc disable output/short-replies --yes
hasnt "$HOME/.claude/CLAUDE.md" "short-replies"
there "$(claude_d output/short-replies)"
cc enable output/short-replies --on-demand --yes
has "$HOME/.claude/CLAUDE.md" '- `~/.claude/claude.d/output/short-replies.md`'
cc enable working/build-not-test --yes
has "$HOME/.claude/CLAUDE.md" "@claude.d/working/build-not-test.md"
hasnt "$HOME/.claude/CLAUDE.md" "test-before-done"
refuses enable no/such-thing --yes
cc enable setting/no-attribution hook/project-memory --yes
has "$HOME/.claude/settings.json" "attribution"

echo "- files of one's own"
mkdir -p "$HOME/.claude/claude.d/garden"
printf '# Tomatoes\n\n- Water them.\n' > "$(claude_d garden/tomatoes)"
cc list garden
has "$dir/out" "Tomatoes"
has "$dir/out" "garden/tomatoes"
hasnt "$HOME/.claude/CLAUDE.md" "tomatoes"
cc enable garden/tomatoes --yes
has "$HOME/.claude/CLAUDE.md" "@claude.d/garden/tomatoes.md"
printf -- '- Sign every commit.\n' | "$bin" new git/signed --when "making a commit" > "$dir/out" 2>&1 || fail "new"
has "$(claude_d git/signed)" "- Sign every commit."
has "$HOME/.claude/CLAUDE.md" "making a commit"
refuses new git/signed --text "- Again."
cc split --yes
has "$(claude_d own/git)" "- Sign commits."
hasnt "$HOME/.claude/CLAUDE.md" "Sign commits."
has "$HOME/.claude/CLAUDE.md" "- Be nice."

echo "- the configuration of one home in another"
cc save "$dir/saved.toml"
cc list --on
sed 1d "$dir/out" | grep -v 'garden/\|git/signed\|own/' > "$dir/on" || true
home second
cc install --config "$dir/saved.toml" --yes
cc list --on
sed 1d "$dir/out" > "$dir/on2"
for id in output/short-replies working/build-not-test setting/no-attribution hook/project-memory; do
  has "$dir/on" "$id"
  has "$dir/on2" "$id"
done
home used

echo "- changed files, updates and backups"
echo "- And be brief." >> "$(claude_d output/plain-language)"
cc update --yes
has "$(claude_d output/plain-language)" "- And be brief."
rm "$(claude_d languages/rust)"
cc update --yes
there "$(claude_d languages/rust)"
picture | grep -v '/state/' > "$dir/one"
cc disable languages/rust hook/statusline --yes
cc restore
picture | grep -v '/state/' > "$dir/two"
diff "$dir/one" "$dir/two" > "$dir/out" || fail "restoring did not bring everything back"
ok
"$bin" > "$dir/out" 2>&1 < /dev/null && fail "the menu needs a terminal"
has "$dir/out" "terminal"

echo "- hooks"
mkdir -p "$HOME/projects/one/.claude"
echo "- [ ] Paint the door" > "$HOME/projects/one/.claude/memory.md"
(cd "$HOME/projects/one" && git init -q . 2>/dev/null) || true
one=$HOME/projects/one
[ -z "$windows" ] || one=$(cygpath -m "$one")
hook() { printf '%s' "$2" | "$bin" hook "$1" > "$dir/out" 2>&1 || fail "hook $1 ended with an error"; ok; }
hook project-memory "{\"hook_event_name\": \"SessionStart\", \"session_id\": \"s\", \"cwd\": \"$one\", \"source\": \"startup\"}"
has "$dir/out" "Paint the door"
hook github-guard "{\"hook_event_name\": \"PreToolUse\", \"session_id\": \"s\", \"cwd\": \"$one\", \"tool_name\": \"Bash\", \"tool_input\": {\"command\": \"git clone https://github.com/a/b\"}}"
has "$dir/out" "deny"
hook rules-on-demand "{\"hook_event_name\": \"PreToolUse\", \"session_id\": \"s\", \"cwd\": \"$one\", \"tool_name\": \"Read\", \"tool_input\": {\"file_path\": \"$one/a.rs\"}}"
# Something is wrong with the input: a hook must never stop the work.
hook usage-week "not json"

echo "- out again"
cc uninstall --purge --yes
hasnt "$HOME/.claude/settings.json" "cc-multitool"
hasnt "$HOME/.claude/settings.json" "attribution"
has "$(claude_d output/plain-language)" "- And be brief."
has "$HOME/.claude/CLAUDE.md" "- Be nice."
has "$HOME/.claude/CLAUDE.md" "garden/tomatoes"
has "$HOME/.claude/CLAUDE.md" "own/git"
gone "$(claude_d languages/rust)"
gone "$HOME/.local/state/cc-multitool"
# What is the user's own is taken away by hand; then everything is as before.
rm -rf "$HOME/.claude/claude.d" "$HOME/projects/one/.git" "$HOME/projects/one/.claude"
printf '# My rules\n\n- Be nice.\n\n## Git\n- Sign commits.\n\n## Tests\n- Run them.' > "$HOME/.claude/CLAUDE.md"
"$python" - "$HOME/.claude/settings.json" <<'PY' || fail "settings.json is not what it was"
import json, sys
value = json.load(open(sys.argv[1]))
assert value == {"model": "opus", "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "true"}]}]}, "zeta": 1}, value
assert list(value) == ["model", "hooks", "zeta"], list(value)
PY
printf '{\n  "model": "opus",\n  "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "true"}]}]},\n  "zeta": 1\n}' \
  > "$HOME/.claude/settings.json"
same "the home in use"

home tools
cc list tools
if grep -q '^ *- *tool/cc-manager ' "$dir/out" || command -v cc-manager > /dev/null || command -v cc-hw > /dev/null; then
  echo "- the programs: skipped here"
else
  echo "- the programs"
  picture > "$dir/before"
  cc enable tool/cc-manager-service --yes
  [ "$("$HOME/.local/bin/cc-manager" --version)" = "cc-manager 1.0.0" ] || fail "cc-manager 1.0.0"
  there "$HOME/.local/share/doc/cc-manager/OLD.md"
  gone "$HOME/.local/README.md"
  has "$HOME/calls" "cc-manager manager setup --service"
  echo 1.1.0 > "$dir/releases/version"
  cc update --yes
  [ "$("$HOME/.local/bin/cc-manager" --version)" = "cc-manager 1.1.0" ] || fail "cc-manager 1.1.0"
  gone "$HOME/.local/share/doc/cc-manager/OLD.md"
  echo 9.9.9 > "$dir/releases/version"
  refuses update --yes
  has "$dir/out" "checksum"
  [ "$("$HOME/.local/bin/cc-manager" --version)" = "cc-manager 1.1.0" ] || fail "the program with a wrong checksum"
  if [ "$(uname -s)" = Linux ]; then
    echo 1.1.0 > "$dir/releases/version"
    cc enable tool/cc-hw --yes
    has "$HOME/calls" "cc-hw install --yes"
    [ "$("$HOME/.local/bin/cc-hw" --version)" = "cc-hw 1.1.0" ] || fail "cc-hw for older systems"
  fi
  cc uninstall --yes
  there "$HOME/.local/bin/cc-manager"
  cc enable output/short-replies --yes
  cc uninstall --tools --purge --yes
  has "$HOME/calls" "cc-manager manager service off"
  has "$HOME/calls" "cc-manager manager --clear"
  rm "$HOME/calls"
  same "the programs"
fi
echo "All $checks checks passed."
