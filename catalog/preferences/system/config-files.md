---
title: Backs up configuration files
summary: A copy with the date before the first change
order: 40
---
# Configuration files

- Before the first change to a configuration file of mine, copy it: `name.2026-01-31.bak` beside it. What is in git needs no
  copy.
- Change only the lines it is about. Order, comments and the rest stay.
- Check the result with the program's own test if it has one (`sshd -t`, `nginx -t`, `visudo -c`), then load it.
- Tell me how to get the old state back.
