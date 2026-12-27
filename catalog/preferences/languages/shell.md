---
title: Shell scripts
summary: Bash that stops at errors, quoted, with the usual traps avoided
load: on-demand
when: writing or changing a shell script
paths: "*.{sh,bash,zsh,fish}"
order: 70
---
# Shell scripts

- `#!/usr/bin/env bash` and `set -euo pipefail`. Quote every variable, `[[ ]]` for conditions, arrays for arguments.
- Check it with `shellcheck`, or at least with `bash -n`.
- Temporary files come from `mktemp` and go with a `trap`.
- Traps: `grep -q` at the end of a pipe fails at random with `pipefail`; `pkill -f NAME` hits the script's own shell;
  `command | tail` hides the exit code of the command.
- A script for others needs none of my aliases, paths or programs, and says what is missing.
- Over about 100 lines, or with real data structures: use the language of the project or Python.
