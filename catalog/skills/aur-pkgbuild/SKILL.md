---
name: aur-pkgbuild
description: Write, update, raise or review Arch Linux PKGBUILDs and .SRCINFO for the AUR - `-bin` packages from release files, `-git` packages built from source (cargo, meson, cmake, make, submodules), `lib32-` packages, `.install` files, the first upload, and a repository that updates packages with workflows. Use whenever a task creates or changes a PKGBUILD, a .SRCINFO or an `aur/` directory, or mentions the AUR, makepkg, updpkgsums, pkgver, pkgrel or "package this for Arch".
title: Arch packages and the AUR
summary: PKGBUILDs for -bin and -git packages, the first upload, updates by workflow
---

# Arch packages for the AUR

## Where they are

- `aur/<package>/PKGBUILD` in the project, usually as a pair: `<name>-bin` from the release files and `<name>-git` from the
  source.
- Packages that are on the AUR are updated by the workflows of `{{aur_repo}}`. It has one folder per package (`PKGBUILD`,
  `.SRCINFO`, a `.gitignore` that lets nothing else in) and one workflow per package. It is the only repository that has
  the key for the AUR. Keep the copy in the project and the one there the same. `git pull --rebase` first: its workflows
  commit too.

## A PKGBUILD

```bash
# Maintainer: Name <address>          copied from another package of the user, never made up

pkgname=foo-bin
_pkgname=foo
pkgver=1.2.3
pkgrel=1
pkgdesc='What it does in one line (prebuilt)'     # -git: '(git version)', lib32: '(32-bit)'
arch=('x86_64')                                   # aarch64 only if it is really built
url='https://github.com/{{github_user|OWNER}}/foo'
license=('GPL-3.0-or-later')                      # SPDX, the same as the LICENSE file
depends=('gcc-libs' 'glibc')
optdepends=('waybar: status bar module')          # 'package: what it is for'
provides=("$_pkgname=$pkgver")                    # -git: provides=("$_pkgname")
conflicts=("$_pkgname")
options=('!debug')                                # -bin; '!strip' if the files are stripped already
source=("$_pkgname-$pkgver-x86_64.tar.gz::$url/releases/download/$pkgver/$_pkgname-$pkgver-linux-x86_64.tar.gz")
sha256sums=('...')                                # from updpkgsums, never by hand

package() {
  cd "$_pkgname-$pkgver-linux-x86_64"
  install -Dm755 "bin/$_pkgname" -t "$pkgdir/usr/bin"
  install -Dm644 LICENSE -t "$pkgdir/usr/share/licenses/$pkgname"
  install -Dm644 README.md -t "$pkgdir/usr/share/doc/$_pkgname"
}
```

- Single quotes for fixed text, double quotes where something is filled in. A short comment for what is not obvious.
- `depends` are the real libraries: `readelf -d FILE | grep NEEDED`, then `pacman -Qo` for the package of each. What is only
  opened at run time (`dlopen`) goes to `optdepends`.
- Downloads get a name with the version in it (`name-$pkgver.ext::URL`).
- Completions go to `/usr/share/bash-completion/completions/`, `/usr/share/zsh/site-functions/` and
  `/usr/share/fish/vendor_completions.d/`.
- `/opt` only for bundles that cannot be taken apart. No `sudo`, no network in `build()`.
- A program that replaces another one also `provides` and `conflicts` with that.
- `lib32-` packages install to `/usr/lib32` and depend on the 64-bit package and `lib32-*` libraries.

## -git packages

```bash
source=("$_pkgname::git+$url.git")
sha256sums=('SKIP')

pkgver() {
  cd "$_pkgname"
  git describe --tags --long --abbrev=7 | sed 's/\([^-]*-g\)/r\1/;s/-/_/g'       # 1.2.3_r4_gabc1234
}
```

- Tags with a `v` need `s/^v//;` in front. Without any tag: `printf 'r%s.g%s' "$(git rev-list --count HEAD)" "$(git rev-parse --short=7 HEAD)"`.
- `makedepends`: `git` and the build system.
- cargo: `cargo fetch --locked` in `prepare()`, `cargo build --frozen --release` in `build()`. If linking fails with the flags of
  makepkg, `options=('!lto')`.
- meson: `arch-meson "$_pkgname" build && meson compile -C build`, `meson install -C build --destdir "$pkgdir"`.
- cmake: `cmake -B build -S "$_pkgname" -DCMAKE_BUILD_TYPE=None -DCMAKE_INSTALL_PREFIX=/usr -Wno-dev`,
  `DESTDIR="$pkgdir" cmake --install build`.
- make: `make PREFIX=/usr`, `make PREFIX=/usr DESTDIR="$pkgdir" install`.
- Submodules are sources of their own, put in place in `prepare()`.
- Quick tests in `check()`.

## After every change

```sh
updpkgsums                                # when there is a source with a checksum; the release has to exist
makepkg --printsrcinfo > .SRCINFO
makepkg -s                                # a test build
namcap PKGBUILD *.pkg.tar.zst             # if it is installed
rm -rf src pkg *.pkg.tar.* DOWNLOADS      # delete the output again
```

`pkgrel` goes up for a change of the packaging only, and back to 1 with a new `pkgver`. A `-bin` package cannot be raised
before its release file exists: then raise nothing and say why. To test a `-git` package before a push, set its source to
`git+file:///path/to/checkout`.

## First upload

Only when the user asks for this package by its name.

1. The name is free on the AUR and not in the official repositories:
   `curl -s 'https://aur.archlinux.org/rpc/v5/info?arg[]=NAME' | jq .resultcount` is 0, `pacman -Si NAME` finds nothing.
2. It follows <https://wiki.archlinux.org/title/AUR_submission_guidelines> and the package guidelines for its language. Read
   them, they change.
3. It builds from the published source, and `.SRCINFO` is fresh.
4. An empty folder with only `PKGBUILD`, `.SRCINFO` and the small files it needs, branch `master`, the user's git author, no
   word about Claude. The account is {{aur_user|the user's own}}.
5. Push it:

   ```sh
   GIT_SSH_COMMAND='ssh -o BatchMode=yes -o IdentitiesOnly=yes -i {{aur_key|KEY}}' git push ssh://aur@aur.archlinux.org/PACKAGE.git master
   ```

6. Look at the package page. The search of the AUR lags a few minutes behind.

## Updates by a workflow

One workflow per package, on a schedule and by hand. Give each its own time.

- `-bin`: `gh api repos/OWNER/REPO/releases/latest --jq .tag_name`; if it differs from `pkgver`, set `pkgver` and
  `pkgrel=1`, run `updpkgsums`, renew `.SRCINFO`, push to the AUR, commit here. Do not raise the version by hand before
  it: the workflow would find nothing to do.
- `-git`: clone the project, compute the version exactly as `pkgver()` does, and go on only if it differs.

The key is a secret of that repository. A workflow cannot make the first upload, the package has to be there.
