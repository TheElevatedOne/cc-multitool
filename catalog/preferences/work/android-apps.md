---
title: Android apps
summary: Material design, settings by category, one APK at the end
load: on-demand
when: building or changing an Android app
paths: AndroidManifest.xml, res/**, *.kt
order: 20
---
# Android apps

- Material 3 the way Google describes it: components, shapes, motion, dynamic colour, light and dark. No style of its own.
- Settings are categories to tap into, not one long page.
- Turning the screen, going back and coming back lose nothing. Content keeps clear of the system bars, and large text fits.
- Ask for a permission when it is needed, say why, and keep working without it.
- Errors are shown in words. The app has a log that I can send you: what was tried, what the phone answered.
- The icon is adaptive, with a one-colour layer for themed icons and PNGs for older versions.
- Every release raises `versionCode`. The release key lies outside the repository; without it there are no updates, so
  remind me to keep a copy.
- Send me one APK when all is done, not one for each step.
- One emulator at a time, without a window, never beside a build, and stopped right after the test.
