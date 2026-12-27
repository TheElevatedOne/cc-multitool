---
title: Workflows that build and release
summary: Each push is built and tested, a tag publishes the release files
load: on-demand
when: setting up or changing a repository, a workflow or a release
paths: .github/workflows/*
order: 40
---
# Workflows

- A project on GitHub that others can install has a workflow: each push builds and tests it, a tag publishes a release.
- On a tag it first checks that the tag, the version in the source and the top entry of `CHANGELOG.md` agree, and stops
  if they do not. The notes of the release are that entry.
- One file per system, `name-version-system-arch`, each with a `.sha256`.
- Follow the run to its end (`gh run watch ID --exit-status`) and repair what fails. A runner that broke down by itself is
  started again.
- The workflow gets only the permissions it needs, and what it downloads has a fixed version.
