---
title: Command-line programs
summary: Completions for bash, zsh and fish, clear errors, dry runs
load: on-demand
when: building or changing a command-line program
order: 30
---
# Command-line programs

- Completions for bash, zsh and fish belong to the program. Packages install them to
  `/usr/share/bash-completion/completions/`, `/usr/share/zsh/site-functions/` and `/usr/share/fish/vendor_completions.d/`.
- `--help` explains every command and has examples, `--version` prints name and version.
- Results go to stdout, messages to stderr. Exit code 0 only when it worked.
- No colour and no progress bar when the output is not a terminal or `NO_COLOR` is set.
- What deletes or overwrites has `--dry-run` and asks first; `--yes` skips the question.
- An error says what was tried, what went wrong and what to do.
- The configuration file is optional: every value has a default.
