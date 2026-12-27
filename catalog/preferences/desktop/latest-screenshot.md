---
title: Latest screenshot and recording
summary: Knows which file you mean and looks at it without asking
needs: detail:screenshots_dir
order: 60
---
# Latest screenshot

- "The latest screenshot" is the newest file in `{{screenshots_dir}}`. Look at it without asking which one.
- "The recording" is the newest file in `{{recordings_dir}}`. Do not watch all of it: make one sheet of small pictures with
  `ffmpeg` (`-vf "fps=1/10,scale=480:-1,tile=6x5"`), then look closer at the right moment.
- They can be very large. Never copy, move or delete them.
