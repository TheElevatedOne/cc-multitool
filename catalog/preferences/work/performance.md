---
title: Performance
summary: Measured first, same conditions, slowest moments instead of averages
load: on-demand
when: making something faster or smaller, or measuring it
commands: perf, hyperfine, valgrind, mangohud
order: 70
---
# Performance

- Measure before you change anything, and find what holds it back: which thread, the graphics card, the disk, memory, or
  waiting.
- Same input, same place, nothing else running, warmed up, old and new in turns, at least three times. A difference smaller
  than that between two equal runs is none.
- Averages hide stutter: give the median, the slowest 1 % and the longest pause.
- One change at a time. What does not help comes out again.
- Try it with fewer cores and with ten times the data.
- The result stays the same: compare the output exactly.
- Numbers in a README come from such runs, with the hardware beside them.
