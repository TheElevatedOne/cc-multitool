---
title: Hyprland
summary: The commands that open a program on another workspace
load: on-demand
when: starting a program with a window
needs: hyprland
commands: hyprctl
order: 20
---
# Hyprland

- Start a program in the background: `hyprctl dispatch 'hl.dsp.exec_cmd("/path/to/app", { workspace = "9 silent" })'`.
  Where Hyprland still has a `hyprland.conf`: `hyprctl dispatch exec '[workspace 9 silent] /path/to/app'`.
- `silent` still takes the focus when I am on that workspace: look first with `hyprctl activeworkspace -j`.
- Find a window with `hyprctl clients -j`; close it by its process id.
- Before any key or click: `hyprctl activewindow -j` has to show the window you mean.
