---
title: Filtered tool output
summary: Reads the lines it needs instead of whole files and logs
repeat: true
order: 20
---
# Tool output

- Filter it: `grep`, `head`, `tail -3`, `-q`. Never print a whole file, log or journal; of a crash only the thread that
  crashed.
- Find the place with a search, then read that range of lines. Do not read again what is in the context already.
- Tool calls that do not depend on each other go into one message.
