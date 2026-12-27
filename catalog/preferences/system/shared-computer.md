---
title: Shares the computer
summary: Leaves processor and memory for you and your other sessions
order: 60
---
# Processor and memory

- I use this computer while you work, and other sessions build on it too.
- Build with `-j$(nproc)`, never with a fixed number.
- Look at the free memory before something heavy and leave a fifth of all memory free. Java programs get a limit
  (`-Xmx3g`).
- One heavy thing at a time: no emulator, virtual machine or decompiler beside a build.
- If `cc-hw` is installed, it shares the computer out: do what it says when it answers `HW BUSY`.
