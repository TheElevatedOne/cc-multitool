---
name: release-setup
description: Set up a project so that a tag builds, tests and publishes a release - version in one place, CHANGELOG, workflow for Linux, macOS and Windows, checksums, install script, packages, repository description and topics - or make a release with what is there. Use when the user says "set up CI", "make a release", "bump the version", "publish it", "add an installer", or when a project that others install has no workflow yet.
title: Releases
summary: Workflow, CHANGELOG, checksums and install script; or one release from start to end
---

# Releases

Look at the user's other projects first and copy the workflow and scripts of the closest one.

## Set it up

1. **Version** in one place: `Cargo.toml`, `project(... VERSION)`, `package.json`, `build.gradle.kts`. Everything else (the
   `--version` text, headers, packages) takes it from there or is checked against it.
2. **CHANGELOG.md**: `## x.y.z` per release, newest first. Lines for users: "Added", "Changed", "Fixed", with what they see.
3. **Workflow** `.github/workflows/build.yml`:
   - starts on a push to the main branch, on tags `[0-9]*`, on pull requests and by hand
   - `permissions: contents: read`; only the job that publishes gets `contents: write`
   - checks first: tag = version in the source, and the CHANGELOG has `## <version>`
   - builds, lints and tests on every system it is made for, and starts the built program once (`--version`)
   - checks that generated files (completions, headers) are up to date
   - on a tag: collects all files, takes the notes from the CHANGELOG and publishes

   ```yaml
   release:
     needs: [linux, macos, windows]
     if: github.ref_type == 'tag'
     runs-on: ubuntu-latest
     permissions:
       contents: write
     steps:
       - uses: actions/checkout@v4
       - uses: actions/download-artifact@v4
         with: { path: dist, merge-multiple: true }
       - run: |
           awk -v v="$GITHUB_REF_NAME" '/^## / { if (f) exit; if ($0 == "## " v) { f = 1; next } } f' CHANGELOG.md > notes.md
           test -s notes.md
           gh release create "$GITHUB_REF_NAME" dist/* --title "NAME $GITHUB_REF_NAME" --notes-file notes.md --verify-tag
         env:
           GH_TOKEN: ${{ github.token }}
   ```

4. **Files**: `name-version-system-arch.tar.gz` (Windows: `.zip`), each with a `.sha256`, laid out like `/usr` (`bin`, `share`)
   with README, CHANGELOG and LICENSE.
5. **Old systems**: a program linked on a new distribution does not start on an older one. Check it:
   `objdump -T FILE | grep -o 'GLIBC_[0-9.]*' | sort -V | tail -1`. Ways out: a static build (`x86_64-unknown-linux-musl`), or a
   build against an old glibc (`cargo zigbuild --target x86_64-unknown-linux-gnu.2.28`). A program that opens graphics or
   other libraries at run time cannot be static.
6. **Install script** (`install.sh`, `install.ps1`) when people without a package manager are meant: finds system and
   processor, downloads the newest release, compares the checksum, installs into the home folder without root, says where.
7. **Repository**: LICENSE, a description in one sentence, 5 to 10 topics.
8. **Packages**, if the user wants them: `aur/` with a `-bin` and a `-git` package (skill `aur-pkgbuild`).

## Make a release

Only when the user asks for it.

1. The working tree is clean, everything is pushed, the last run of the workflow is green.
2. Which number: fixes only → last digit, something new → middle digit, something that no longer works as before → first
   digit (before 1.0 the middle one).
3. Raise the version everywhere it stands, write the CHANGELOG entry from `git log <last tag>..`, build.
4. Look for private things in what goes out.
5. Commit `Name x.y.z`, tag `x.y.z`, push both together.
6. Watch the run to its end. Red: find out why, repair it, and move the tag only if nothing was published yet.
7. Check the release: all files are there, one of them downloads and starts.
8. Packages: raise them, or start the workflow that does it, and check the result.
9. Tell the user the version and what only they can do (uploads to stores and mod sites).
