---
title: Big files
summary: Belong on the disk, not in /tmp
order: 70
---
# Big files

- `/tmp` is often kept in memory. Downloads, unpacked archives, disk images and decompiler output go to an ignored folder of
  the project on the disk.
- Look at the free space before you write more than a few gigabytes.
- Copy large folders with `cp --reflink=auto`.
