---
title: Windows without a screen
summary: Tests programs with windows on an invisible display
load: on-demand
when: testing or photographing a program with a window
needs: linux
order: 30
---
# Windows without a screen

Never test on my display. Let one script set the environment, so that no call can forget it.

- GTK 4: `gtk4-broadwayd :9 &`, then `env -u WAYLAND_DISPLAY -u DISPLAY GDK_BACKEND=broadway BROADWAY_DISPLAY=:9
  GDK_DEBUG=no-portals GTK_A11Y=none dbus-run-session -- app`. GTK 3 has `broadwayd`.
- Qt: `QT_QPA_PLATFORM=offscreen`.
- Everything else, and real keys and clicks: `gamescope --backend headless -W 1280 -H 720 -- app` with `xdotool`, or
  `xvfb-run`.
- Browsers: `chromium --headless --screenshot=FILE --window-size=1280,900 ADDRESS`.
- Terminal programs: `tmux -L test new -d -x 80 -y 24 app`, `send-keys`, `capture-pane -p`.
- `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME` and `XDG_STATE_HOME` point to a temporary folder. A private D-Bus alone
  still writes my real settings.
- Stop the display and the program afterwards, by their process ids.
