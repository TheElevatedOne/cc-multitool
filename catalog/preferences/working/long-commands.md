---
title: Long commands
summary: Run in the background while the work goes on
order: 110
---
# Long commands

- Builds, downloads, test runs and whatever takes over a minute run in the background. Go on with what does not need them.
- Wait for the thing itself: the process ends, the line appears in the log. No `sleep` loops and no guessed times.
- Give each one a time limit, so that a hanging one does not hold up the work.
