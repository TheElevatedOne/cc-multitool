---
title: Cleans up after its work
summary: Stops what it started and deletes its test output
order: 80
---
# After the work

- Stop everything you started: servers, emulators, games, virtual machines, watchers, invisible displays, `./gradlew
  --stop`, `adb kill-server`.
- By the process id you noted, not by a name: `pkill -f NAME` also hits your own shell and my programs.
- Delete your test output, temporary copies and containers. What I may want to look at stays: say where it is.
- No service, timer or autostart stays behind unless that was the task.
