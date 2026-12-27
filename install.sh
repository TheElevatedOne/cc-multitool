#!/bin/sh
# Downloads the newest cc-multitool, checks it and starts its menu. Nothing is installed before you choose "Install"
# there; the program then goes to ~/.local/bin. No root is needed.
#
#   curl -fsSL https://raw.githubusercontent.com/TheElevatedOne/cc-multitool/main/install.sh | sh
#
# What follows `sh -s --` goes to the program, for a computer where nobody sits at the menu:
#
#   curl -fsSL https://raw.githubusercontent.com/TheElevatedOne/cc-multitool/main/install.sh | sh -s -- install --profile recommended --yes
set -eu

# In a function, so that a script that arrived only in part does nothing.
main() {
  name=cc-multitool
  github=${CC_MULTITOOL_RELEASES:-https://github.com}/TheElevatedOne/$name

  case $(uname -s) in
    Linux) system=linux ;;
    Darwin) system=macos ;;
    MINGW* | MSYS* | CYGWIN*) stop "on Windows use install.ps1, see $github" ;;
    *) stop "there is no download for $(uname -s): build it from source, see $github" ;;
  esac
  case $(uname -m) in
    x86_64 | amd64) arch=x86_64 ;;
    aarch64 | arm64) arch=arm64 ;;
    *) stop "there is no download for this processor ($(uname -m)): build it from source, see $github" ;;
  esac
  # A shell for Intel on Apple Silicon.
  if [ "$system" = macos ] && [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || true)" = 1 ]; then
    arch=arm64
  fi

  # From a package manager: that one updates it.
  installed=$(command -v $name || true)
  if [ -n "$installed" ] && [ "$installed" != "$HOME/.local/bin/$name" ]; then
    echo "$name is installed already: $installed"
    start "$installed" "$@"
    return
  fi

  tag=$(latest "$github/releases/latest")
  [ -n "$tag" ] || stop "cannot reach $github"
  file=$name-$tag-$system-$arch
  dir=$(mktemp -d "${TMPDIR:-/tmp}/$name.XXXXXX")
  trap 'rm -rf "$dir"' EXIT
  echo "Downloading $name $tag"
  fetch "$github/releases/download/$tag/$file.tar.gz" "$dir/$file.tar.gz"
  fetch "$github/releases/download/$tag/$file.tar.gz.sha256" "$dir/$file.tar.gz.sha256"
  (cd "$dir" && checksum "$file.tar.gz.sha256") || stop "the download is damaged: its checksum is wrong"
  tar -xzf "$dir/$file.tar.gz" -C "$dir"
  start "$dir/$file/bin/$name" "$@"
}

stop() {
  echo "cc-multitool: $*" >&2
  exit 1
}

fetch() {
  if command -v curl >/dev/null; then
    curl -fsSL --retry 3 -o "$2" "$1" || stop "cannot download $1"
  elif command -v wget >/dev/null; then
    wget -q -O "$2" "$1" || stop "cannot download $1"
  else
    stop "curl or wget is needed"
  fi
}

# The newest version: the address leads to its page.
latest() {
  if command -v curl >/dev/null; then
    curl -fsS -o /dev/null -w '%{redirect_url}' "$1"
  elif command -v wget >/dev/null; then
    wget -S -O /dev/null "$1" 2>&1 | sed -n 's/^ *[Ll]ocation: *\([^ ]*\).*/\1/p' | head -n 1
  else
    stop "curl or wget is needed"
  fi | sed -n 's#.*/releases/tag/\([0-9A-Za-z._-]*\).*#\1#p'
}

checksum() {
  if command -v sha256sum >/dev/null; then
    sha256sum -c "$1" >/dev/null 2>&1
  else
    shasum -a 256 -c "$1" >/dev/null 2>&1
  fi
}

# This script comes through a pipe: the program gets the keyboard back.
start() {
  program=$1
  shift
  if (: </dev/tty) 2>/dev/null; then
    "$program" "$@" </dev/tty
  elif [ $# -gt 0 ]; then
    "$program" "$@" </dev/null
  else
    stop "the menu needs a terminal. Without one: ... | sh -s -- install --profile recommended --yes"
  fi
}

main "$@"
