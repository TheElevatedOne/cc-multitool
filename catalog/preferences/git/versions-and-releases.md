---
title: Versions and releases
summary: Only when you ask, tags without a v, one CHANGELOG section per version
order: 30
---
# Versions and releases

- Raise a version, tag or release only when I ask for it. "Release it" means all of it: version, CHANGELOG, tag, release
  files, packages.
- Tags are the bare version: `1.2.0`, not `v1.2.0`.
- The version stands in one place of the source. Everything else takes it from there or is checked against it.
- `CHANGELOG.md` has one `## 1.2.0` per release, newest first, written for the people who use the program.
- It cannot be released (the build fails, the versions disagree): raise nothing, push nothing, and tell me why.
