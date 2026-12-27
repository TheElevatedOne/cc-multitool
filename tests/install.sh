#!/bin/sh
# Tries install.sh (on Windows install.ps1) with finished archives: a server on this computer plays GitHub.
#   tests/install.sh <version> <directory with the archives>
set -eu
version=$1
here=$(cd "$(dirname "$0")" && pwd)
archives=$(cd "$2" && pwd)
dir=$(cd "$(mktemp -d)" && pwd -P)
server=
trap '[ -z "$server" ] || kill "$server" 2>/dev/null || true; rm -rf "$dir"' EXIT
unset XDG_CONFIG_HOME XDG_STATE_HOME XDG_DATA_HOME XDG_CACHE_HOME CLAUDE_CONFIG_DIR APPDATA LOCALAPPDATA 2>/dev/null || true
python=$(command -v python3 || command -v python)

echo "$version" > "$dir/version"
"$python" "$here/stand-ins.py" releases "$dir" "$archives" &
server=$!
tries=0
until [ -e "$dir/address" ] || [ "$tries" -ge 150 ] || ! kill -0 "$server" 2> /dev/null; do
  tries=$((tries + 1))
  sleep 0.2
done
CC_MULTITOOL_RELEASES=$(cat "$dir/address")
HOME="$dir/home"
mkdir "$HOME"
export CC_MULTITOOL_RELEASES HOME

case $(uname -s) in
  MINGW* | MSYS* | CYGWIN*)
    USERPROFILE=$(cygpath -w "$HOME")
    export USERPROFILE
    exe=.exe
    install() {
      powershell -NoProfile -ExecutionPolicy Bypass -Command \
        "& ([scriptblock]::Create((Get-Content -Raw '$(cygpath -w "$here/../install.ps1")'))) $*"
    }
    ;;
  *)
    exe=
    # Through a pipe, as in the README.
    install() { cat "$here/../install.sh" | sh -s -- "$@"; }
    ;;
esac

install install --profile minimal --yes
"$HOME/.local/bin/cc-multitool$exe" --version | grep -qx "cc-multitool $version"
test -f "$HOME/.claude/claude.d/output/short-replies.md"
grep -q "short-replies" "$HOME/.claude/CLAUDE.md"
[ -n "$exe" ] || test -f "$HOME/.local/share/fish/vendor_completions.d/cc-multitool.fish"
# Nothing is left of the download.
! ls "${TMPDIR:-/tmp}" | grep "cc-multitool\."
# A second time nothing changes.
install install --profile minimal --yes | grep -q "Nothing to do"
# A version whose files are not there.
echo 0.0.0 > "$dir/version"
! install install --profile minimal --yes 2>/dev/null
echo "The install script works."
