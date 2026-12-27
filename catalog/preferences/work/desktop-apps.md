---
title: Desktop applications
summary: Follow the system theme, settings by category, a folder of their own
load: on-demand
when: building or changing an application with windows
paths: "*.ui, *.blp, *.qml, *.desktop, *.metainfo.xml"
order: 10
---
# Desktop applications

- The app follows the system: theme, light and dark, font, scaling. No colours written into the code, no forced dark mode,
  no style of its own.
- Settings are categories that open, not one long page. A change works at once.
- Window class (Wayland app id, `WM_CLASS`) is the name in lower case with dashes, `photo-sorter`. Another kind of window
  gets a suffix, `photo-sorter-preview`.
- Files lie in the folders for it (`~/.config`, `~/.local/share`, `~/.cache`), nothing loose in the home folder. The
  settings of another app are imported only when the user asks for it, and never changed.
- Slow work never blocks the window: lists fill while they load, long jobs show progress and can be stopped. Think of
  10,000 entries.
- Everything works with the keyboard, and the focus can be seen.
- `--help` and `--version`; for tests `--self-test` and `--screenshot FILE`, which work without a real screen.
- It comes with a `.desktop` file, AppStream data and an icon that pass their validators, and prints no warnings in a
  terminal.
