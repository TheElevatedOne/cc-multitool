---
name: other-modding
description: Make, repair, test and package mods for games with an engine of their own, as native DLLs written in Rust - Elden Ring and other FromSoftware games with Mod Engine 3 (me3), Monster Hunter World with Stracker's Loader, and other games without Unity or Unreal. Use for any such mod, for me3, Elden Mod Loader, nativePC/plugins, MtDTI, hooks, byte patterns, a game trainer or a Nexus Mods page of such a game.
title: Mods for other engines
summary: Native Rust DLLs for Elden Ring, Monster Hunter World and other engines
---

# Mods for games with an engine of their own

Projects to copy from: [elden](https://github.com/TheElevatedOne/elden) (Elden Ring: settings page, picture, speed),
[AnimationSkip](https://github.com/TheElevatedOne/AnimationSkip),
[MultipleAutomaticShoutouts](https://github.com/TheElevatedOne/MultipleAutomaticShoutouts) and
[AutoFertilizer](https://github.com/TheElevatedOne/AutoFertilizer) (Monster Hunter World). Look at the user's own mods first.

## 1. First

- Which loader do the mods of this game use, and what is there already? Read the page and the source of mods that do something
  similar. Rewriting somebody's mod: keep its settings file, name the author, respect the licence.
- **Offline only** where a game has an anti-cheat. Never a way around the anti-cheat itself, nothing that helps against other players.
- The program file may be encrypted on the disk. Read it in the running game, where it is decrypted, and let the mod find its places there
  too.

## 2. The DLL

- Rust, edition 2024, `crate-type = ["cdylib"]`, target `x86_64-pc-windows-gnu`, linker `x86_64-w64-mingw32-gcc`. Release: `lto`,
  `codegen-units = 1`, `strip`, `panic = "unwind"`. The compiler can lie in the project (`.tools/`).
- `DllMain` only starts a thread. The thread: opens the log, writes name and version, reads the settings and logs what is wrong in them, checks
  the version of the game, waits (with a limit) until the game is ready, hooks, and logs one line per feature.
- **A panic never leaves the DLL**: `catch_unwind` around everything the game calls, a panic hook that writes to the log.
- The log is `<Name>.log` beside the DLL, new at every start, written by a thread of its own. Never write to the disk from a thread of the game.
- Settings are `<Name>.toml` beside the DLL, every key with a comment, defaults when it is missing, values out of range corrected with a line in
  the log. Every fix has its own key.
- `std` on this target: `thread_local!` with a destructor and `Mutex` cost time in a hook that runs thousands of times per frame.
- The DLL imports only libraries that every Windows 10 has (`objdump -p | grep 'DLL Name'`).

## 3. Find the places

- By class names (RTTI, or the engine's own type information), texts, names of shaders and byte patterns with wildcards. One place found, then the
  neighbours from there.
- Fixed addresses only together with a check of the game's version **and** of the bytes at the place. Wrong version: log it and change
  nothing.
- A pattern has to fit exactly once. Zero or two hits: this feature is off, the others work.
- Write to every place what it is and how it was found.
- Other mods search the same code. Do not overwrite bytes that a well-known mod looks for: hook behind them. A jump that is there already
  belongs to another mod: say so in the log.

## 4. Hooks

- A hook replaces whole instructions, with a trampoline for the original. Hold the other threads while you write, and look that none stands in
  the bytes.
- Prefer one general place (the update of all menus) to twenty special ones.
- Speeding something up: many small steps of the game's own time, not one long one, or keyframes are skipped.
- Nothing runs where it is not needed: check the state of the game (menu, loading, quest) first.
- Test the hook code without the game: a small program that loads the DLL under Wine with made-up objects.

## 5. Elden Ring and other FromSoftware games

- Loader: Mod Engine 3. A profile names DLLs and asset packages:

  ```toml
  profileVersion = "v1"

  [[supports]]
  game = "eldenring"

  [[natives]]
  path = "ERXY.dll"
  ```

  Never change a file in the game's folder; it is started through the profile, offline.
- [fromsoftware-rs](https://github.com/vswarte/fromsoftware-rs) has the classes of the engine: pin a commit and look at its licence.
- Parameters are read by name of the table and row, not by offset.
- Several mods of one author are independent: each works without the others.

## 6. Monster Hunter World

- Loader: Stracker's Loader. Plugins are `nativePC/plugins/<Name>.dll`. Changing code needs a mod that switches off the game's check of its own
  code (CRC bypass): name it as a requirement.
- The classes of the engine carry type information (`MtDTI`) with name and parent: it leads from a name like `uGUI...` to the tables and
  functions.
- The code is encrypted until the start has got far enough: wait for the type information, at most two minutes.
- During a quest pass everything through unchanged, unless the feature is for quests.

## 7. Test

- Tell the user before a game appears on their screen. Better a hidden one: headless gamescope, own prefix, a copy of the save, no network, no
  sound. Never in the same command as a build: both need the memory.
- Back up saves, settings and logs before every run.
- Reading a recording of the user: one sheet of small pictures first, then the right seconds frame by frame.

  ```sh
  ffmpeg -v error -skip_frame nokey -i V.mkv -vf "fps=1/10,scale=480:-1,tile=6x5" -frames:v 1 sheet.png
  ffmpeg -v error -ss 24 -t 3 -i V.mkv -vf "fps=10,scale=260:-1,tile=8x4" -frames:v 1 zoom.png
  ```
- Graphics: a run that ends with a lost card is the last one until the cause is found. Ask for further ones with a limit (how many minutes, what
  stops it), and keep to it.
- A texture or buffer of the game is let go 8 frames after its last use at the earliest.
- Not tested in the game: the README and the reply say so.

## 8. Publish

- `make package` gives the same zip every time: `<Name>/` with the DLL, settings, `README.txt`, LICENSE and the licences of what is in it, or laid
  out so that it unpacks into the game's folder.
- `README_NEXUS.bbcode` says the same as the README without the build instructions. Badge, one sentence, what it changes (table),
  requirements, installation with the lines the log should show, settings, known problems.
- `CHANGELOG.md` says for a fix what it was like before.
- Release on GitHub by a workflow on Ubuntu with MinGW. On Nexus Mods the user uploads and ticks that AI was used.
- Pictures come from the game, or from open icon sets with their licence beside them.
