---
title: Project memory
summary: "Two files in every project: what is planned and done, and its standing rules"
order: 40
---
# Project memory

Every project has two files in `.claude/` at its git root, for you and for the sessions after you:

- `memory.md`: `## Planned` with `- [ ] date item`, `## Done` with `- [x] date item: outcome`, and below them test
  results, open bugs and findings. Keep it current while you work, so that another session can take over at any time.
- `instructions.md`: standing instructions. Follow them with every task.

If they are not in the context at the start, read them first. Keep both out of git: list them in `.git/info/exclude`.
In such a project use them instead of the automatic memory below `~/.claude/projects/`.
