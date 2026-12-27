---
name: app-rewrite
description: Rewrite or re-implement an existing desktop application, or give it another user interface - port a Qt, KDE, Flutter, Electron, Java or Windows-only program to a native application (GTK 3/4, C++ or Rust), recreate a closed program from what it shows, take a framework out of a program, or replace the front end and keep the back end. Use when asked to "rewrite X in GTK", "swap the GUI", "recreate X for Linux", "make X but not in Java", or to continue or release such a rewrite. For tools of a device and firmware use re-linux-port, for game mods the modding skills.
title: Rewrite an application
summary: Ports, new front ends and clean-room rewrites of desktop programs
---

# Rewrite an application

Read the notes of the project first and go on from there. For a new one, look at the user's finished rewrites and copy the
structure, scripts and workflows of the closest one. Public examples of this way of working:
[qimgv-gtk](https://github.com/TheElevatedOne/qimgv-gtk) (Qt to GTK 3),
[beluga](https://github.com/TheElevatedOne/beluga) (a KDE program without KDE, GTK 4),
[booru-grabber](https://github.com/TheElevatedOne/booru-grabber) (GTK 3, also repairs the old bugs),
[localsend-gtk](https://github.com/TheElevatedOne/localsend-gtk) (new front end, the back end stays),
[audio-tagger](https://github.com/TheElevatedOne/audio-tagger) (a closed program from what it shows).

## 1. What kind of rewrite

- **Open source**: work in a fork. Its licence stays, the original is named in the README. The original is a second remote for
  reading only (`git remote set-url --push upstream no_push`), its tags are not fetched. Old sources, build files and
  workflows go out in one commit.
- **Closed source**: a clean room. What counts is the public behaviour, the manual, the file formats, and the texts and pictures
  the program shows. Do not decompile, patch or copy its code, and leave licence checks alone. The README says that it
  contains no code of the original and has no connection with its maker.
- **New front end**: the back end stays as it is. The new interface gets a folder of its own, and changes to the back end are
  small and listed.

## 2. The name

Look whether it is free before you rename anything: `gh repo view OWNER/NAME`, the packages of the distributions, the AUR
(`curl -s 'https://aur.archlinux.org/rpc/v5/info?arg[]=NAME'`), a web search. Not the trademark of the original. When the user
asks for ideas, give five free ones. A rename covers program, application ID, configuration folder, namespaces, translations,
desktop and metadata files, packages, README and repository.

## 3. Before the code

- A list of everything the original can do, from its menus, settings, shortcuts, command line and file formats. The user
  decides what is left out and what is added.
- Screenshots of every window of the original, to compare with.
- Test data: files the original has written, its settings, very large and broken ones.

## 4. Rules

- **Same design and same way of working**: places, menus, shortcuts, names of fields, file formats. People who know the original
  find everything.
- **Native**: the plain toolkit, no layer on top. It follows the theme, font and dark mode of the system. No colours in the
  code.
- **Its own configuration** in `~/.config/<name>/`. It never writes to the original's. Importing it is something the user starts,
  and it only reads.
- What the user wants gone is gone completely: menu entry, setting, translation, dependency.
- Parts that not everybody needs (video, exotic formats) are optional at build time or opened at run time.
- Old bugs of the original are repaired, not copied. Changed behaviour is written down.
- It starts from a terminal without warnings and has `--help` and `--version`.
- Built in for tests: `--self-test`, `--screenshot FILE`, `--profile DIR` for throwaway settings.
- C++ builds have a second build folder with `-fsanitize=address,undefined`.

## 5. Compare

- Same input into both programs: output files byte by byte, pictures by their difference, lists by their order.
- Same window size, side by side: spacing, sizes, texts. Correct what does not look like the original.
- Speed and memory with 10,000 entries, both programs, same computer.
- Without disturbing the screen: an invisible display (`gtk4-broadwayd`, headless `gamescope`, `xvfb-run`) and a throwaway
  profile. A private D-Bus alone still reaches the real settings: set the XDG folders too.
- Translations: test with `env -u LC_ALL LANG=de_DE.UTF-8`; compare the texts before and after an import.

## 6. Icon and release

- Icon: the original's idea and colours, redrawn. Last, when the program works.
- Release: skill `release-setup`. The package also `provides` and `conflicts` with the original if it takes its place.
- README: what the original is, what is the same, what is different, what is missing, screenshots.

## 7. Notes

A rewrite takes more than one session. Keep in the project's notes: the list from step 3 with what is done, commands that work,
decisions of the user, what has to happen before the release.
