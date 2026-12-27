---
name: unreal-modding
description: Make, repair, test and package mods for games on Unreal Engine 4 and 5 - a DLL that changes console variables and engine functions at run time, _P.pak files with changed assets, better graphics, higher frame rates, ultrawide, menus built from the game's widgets. Use for any mod of an Unreal game (Venineth, Solar Ash and others), when a game folder contains Engine/Binaries or a file named Game-Win64-Shipping.exe, or for .pak, .uasset, UE4SS, repak or UAssetAPI.
title: Unreal mods
summary: Console variables and engine fixes from a DLL, pak files, hidden tests, Nexus pages
---

# Unreal mods

Projects to copy from: [nuts](https://github.com/TheElevatedOne/nuts) (Venineth, UE 4.23: ray tracing, FSR, textures, settings page) and
[SolarOptimizer](https://github.com/TheElevatedOne/SolarOptimizer) (Solar Ash, UE 4.25: engine fixes for speed). Look at the user's
own mods first.

## 1. Which engine is it

- `strings -el -n 12 *-Win64-Shipping.exe | grep '++'` gives the branch and number: `++UE4+Release-4.23-CL-9631420`. A name of the
  studio in it means a changed engine.
- The exe is `<Game>/Binaries/Win64/<Game>-Win64-Shipping.exe`, the assets are in `<Game>/Content/Paks`. UE 5 also has `.ucas` and
  `.utoc`.
- Direct3D 11 or 12: from the log (`%LOCALAPPDATA%/<Game>/Saved/Logs`), the imports, or a frame capture.
- The source of the engine helps to read what a function does: `EpicGames/UnrealEngine` on GitHub, after the user has linked their
  Epic account. For reading only. No line of it goes into the mod or the repository.

## 2. Which way

| Wanted | Way |
|---|---|
| Graphics settings, view distance, shadows, frame limit | `Engine.ini` for a first try, then console variables from a DLL |
| Repairing a stutter or a slow function | DLL with hooks |
| Other textures, sounds, meshes, Blueprint values | `*_P.pak` |
| Game logic, items, own menus | UE4SS (Lua or C++) if it supports the version, or a DLL |

`Engine.ini` does not reach variables the game sets again later. A DLL can hold them.

## 3. The DLL

- Rust for `x86_64-pc-windows-gnu` with the `windows` crate, `crate-type = ["cdylib"]`, `panic = "unwind"` and `catch_unwind` around everything
  the game calls. Tools of the build lie in the project (`.tools/`), nothing goes into the system.
- It loads as a stand-in for `dxgi.dll` beside the exe and passes all its functions on. On Linux: launch option
  `WINEDLLOVERRIDES="dxgi=n,b" %command%`. Never as `xinput1_3.dll`: Steam Input stops working.
- `DllMain` only starts a thread. That thread writes the version into the log, reads the settings and waits until the engine is up.
- Settings are in a TOML file beside it. Comments of the player survive when the mod writes it. Each fix has its own key.
- Checks at the start what the graphics card and the system can do, writes it into the log and switches off the single features that
  cannot work.

### Finding things

- **No fixed addresses.** Look for a text the function uses, then for the code that refers to it, then compare the bytes you expect.
  Names of render passes and profiler scopes are good texts. Not found: this feature is off, and the log says so.
- `GNames`, `GUObjectArray` and `ProcessEvent` give access to every object, property and function by name.
- **Console variables**: find the console manager through the text of `ProcessUserConsoleInput`, then use its virtual functions. Their places
  change with the version. Seen so far (check them, a studio may have changed the engine): 4.23: manager 8 and 20, variable 14 and 16,
  `ProcessEvent` 66. 4.25: find a variable 22, `CallAllConsoleVariableSinks` 10, variable flags 3, set 16, read a float 19.
- Hooks on Direct3D go in through the virtual tables of the device and the context. Other overlays sit there too: keep what was there and
  call it.
- Never let go of a texture or buffer that the card may still use: wait at least 8 frames after the last use.

## 4. Pak files

- `<Game>-WindowsNoEditor_0_P.pak`: the `_P` gives it priority over the game's own. The original stays as it is.
- `repak` or `UnrealPak` packs and unpacks, `UAssetAPI` changes packages. Version of the pak format and engine version must fit.
- Some games encrypt their index or their packages. A key that you find stays on this computer: never in the repository, a log or a page.
- Textures keep their size in powers of two, their format and their mip levels; test one before you make a thousand.
- Put a pak away by renaming it (`.pak.off`); an open one cannot be changed while the game runs.

## 5. Make it faster

1. What is the limit? `r.ScreenPercentage 50`: no change means processor. Then which thread: game, render, RHI.
2. Switch one variable every 4 seconds in one and the same run, at one place, and log both averages. Comparing two runs of a ride is
   worthless: the same settings gave 57 and 112 frames.
3. Log every frame that takes twice as long as its neighbours, with place and what was loading.
4. A slow computer can be imitated: `taskset` to 4 threads **and** `WINE_CPU_TOPOLOGY`, a lower limit for the graphics memory.
5. Repair the biggest first. Seen in real games:
   - the render thread waits for an answer of the graphics card in the same frame (occlusion, distance fields): take the answer some
     frames later
   - no RHI thread with Direct3D 11
   - names (`FName`) built from text in every call, waiting for the lock of the memory allocator while an area loads
   - far too many small objects that cast shadows (`r.Shadow.RadiusThreshold`), cascades nobody sees
   - cloth and physics that are prepared when they come into view
   - too little time per frame for loading (`s.AsyncLoadingTimeLimit`, `s.LevelStreamingActorsUpdateTimeLimit`)
   - shaders made while playing
6. `t.MaxFPS 0` may turn on the engine's smoothing at 62: set a high number instead.
7. The default settings do not change the picture. Cuts that can be seen are presets the player chooses.

## 6. Better picture

Upscaling and frame generation need the motion and depth of the engine and its temporal jitter; look how the game's own TAA gets them and
put the new pass in its place. Draw into own textures. Pause and photo mode repeat a frame: do not collect history there. A preset
"Original" gives exactly the unmodded picture: prove it with a difference of two screenshots.

## 7. Settings in the game

Build the page from the game's own widgets (find the class of the options page, create its rows, answer their events). Then it has the right
font, sounds and controller support by itself. An overlay is the last resort.

## 8. Test

- Hidden: headless gamescope, a folder of links to the game with own `Binaries`, own Wine prefix, a copy of the save, no sound
  (`winepulse.drv,winealsa.drv,wineoss.drv=d`), a scripted controller. Tell the user before anything appears on their screen.
- The game writes its save in every run: work on the copy.
- After an error of the graphics card (`device removed`, a line in the kernel log) stop all runs, find the cause by reading, and ask
  before you start the next one. The whole desktop can hang.
- Test on Windows, NVIDIA and Intel is usually not possible: say so on the page.

## 9. Publish

- `make install` puts the files into the game, `make uninstall` takes all of them out. Files of older mods are moved away, not deleted.
- Nexus Mods: `README_NEXUS.bbcode` in git; `nexus/` (not in git) gets the zip, the description and pictures from `make package`. Paths in the
  zip start at the game's folder. The user uploads, and has to tick that AI was used.
- In the archive: licence texts of everything in it (FidelityFX, compilers, crates).
