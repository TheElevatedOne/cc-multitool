---
name: unity-modding
description: Make, repair, test and package mods for Unity games with BepInEx 5 (Mono), BepInEx 6 (IL2CPP) or MelonLoader - Harmony patches, hooks, settings in the game's menu, hidden test runs under Proton, Thunderstore packages. Use for any mod of a Unity game (Risk of Rain 2, Hollow Knight Silksong, Sable, Signalis, Valheim, Lethal Company and others), for BepInEx, MelonLoader, HarmonyX, R2API, MMHOOK, r2modman or Thunderstore, or when a game folder contains UnityPlayer.dll.
title: Unity mods
summary: BepInEx and MelonLoader, Mono and IL2CPP, settings, hidden tests, Thunderstore
---

# Unity mods

Projects to copy from: [FasterStartup](https://github.com/TheElevatedOne/FasterStartup) and
[KarmaLocking](https://github.com/TheElevatedOne/KarmaLocking) (Risk of Rain 2, BepInEx 5),
[Spool](https://github.com/TheElevatedOne/Spool) (Silksong, BepInEx 5),
[sable-modding](https://github.com/TheElevatedOne/sable-modding) (IL2CPP, BepInEx 6),
[signalis](https://github.com/TheElevatedOne/signalis) (IL2CPP, MelonLoader). Look at the user's own mods first.

## 1. Which game is it

| In the game's folder | Means | Loader | Target framework |
|---|---|---|---|
| `<Game>_Data/Managed/Assembly-CSharp.dll` | Mono | BepInEx 5 | `netstandard2.1`, for older Unity `net472` or `net35` |
| `GameAssembly.dll`, `il2cpp_data/Metadata/global-metadata.dat` | IL2CPP | BepInEx 6 (`be` builds) | `net6.0` |
| the same | IL2CPP | MelonLoader 0.5 / 0.6 and newer | `net472` / `net6.0` |

- Take the loader that the other mods of this game use: see its page on Thunderstore or Nexus Mods. Two loaders in one game do not
  get along.
- Unity version: `strings <Game>_Data/globalgamemanagers | head -1`, or the properties of `UnityPlayer.dll`.
- With IL2CPP the classes of the game exist only after the loader has started the game once: it makes them in
  `BepInEx/interop/` or `MelonLoader/Managed/` (`MelonLoader/Il2CppAssemblies/`). Build against those.
- Under Proton the loader needs `WINEDLLOVERRIDES="winhttp=n,b" %command%` (BepInEx) or `version=n,b` (MelonLoader) in the launch
  options. r2modman and Gale do that by themselves.

## 2. Project

One repository per game, one folder per mod, shared scripts in `tools/`. Each mod:

```
Makefile              build, install, uninstall, package, check, clean
thunderstore.conf     NAMESPACE, NAME, VERSION, DESCRIPTION, WEBSITE_URL, DEPENDENCIES
src/<Name>/           <Name>.csproj, Info.cs (GUID, name, version), Plugin.cs, one file per feature
README.md             for GitHub, with build instructions
README_MOD.md         the page on the mod site, without them
CHANGELOG.md          ## x.y.z, newest first
icon.png              256 x 256
```

- `LangVersion latest`, `Nullable disable`, `AppendTargetFrameworkToOutputPath false`. Folders of the game and the profile are
  properties that the Makefile can set (`-p:GameDir=...`). References to files of the game have `Private="false"` and are never
  committed.
- ID: `com.<team in lower case>.<Name>`. The team on Thunderstore is {{thunderstore_team|the user's}}.
- The version stands in `Info.cs`; the package script compares it with `thunderstore.conf` and the CHANGELOG.

## 3. Rules

- **Use the libraries of that game's community** instead of writing your own: for Risk of Rain 2 R2API modules, RoR2BepInExPack,
  MMHOOK and Risk Of Options, for others what their most-used mods depend on. Add one only when you call it.
- **Everything is off or like the original game** until the player changes it.
- **Settings are in the game's own menu**, through the settings mod of that game (Risk Of Options, ModMenu, ...) as an optional
  dependency: the code for it is in a class of its own that is only touched when that mod is loaded. No IMGUI window. The words are
  those of the game; an option that depends on another one is indented and greyed.
- **Multiplayer**: prefer what only the host needs, so that players without the mod can join. Say on the page who needs it.
- Everything a feature hooks is hooked when it is first switched on, and one that fails is off with a line in the log. The others
  keep working.
- Nothing allocates in every frame: no LINQ, closures, boxing or strings in `Update` and patches that run often.

## 4. Look things up

- Mono: `ilspycmd -p -o OUT Assembly-CSharp.dll`, then search. Never guess a name or a signature.
- IL2CPP: signatures from the generated assemblies with `ilspycmd`; the code itself from Il2CppDumper or Cpp2IL (names and
  addresses) and Ghidra. Symbols of `UnityPlayer.dll` are on `symbolserver.unity3d.com`.
- State machines (PlayMaker) and names of objects are in the asset files: read them with UnityPy.

## 5. Patches

- Harmony prefix and postfix first, a transpiler or an `IL.` hook only when it must be in the middle of a method.
- With several overloads name the parameter types. For `async` and coroutine methods patch `MoveNext` of the generated class.
- BepInEx 5 beside MonoDetour and prepatchers: finalizers and `__state` can make a method unusable ("Method has zero rva"). A prefix and a
  postfix with a static field do the same.
- MMHOOK is made again after a game update when the game starts once. Until then hooks on new methods do not compile.
- `make check` without starting the game: a small test with Mono.Cecil that every patched method exists, is not ambiguous and has
  the parameters the patch names. Run it after every update of the game.

## 6. IL2CPP traps

- Interop objects are wrappers: compare with `==`, convert with `TryCast<T>()`, not with `as`.
- Own components have to be registered (`ClassInjector.RegisterTypeInIl2Cpp<T>()`), with a constructor that takes `IntPtr`.
- A delegate the game keeps needs a reference on your side too, or it is collected.
- Methods that nobody calls are cut out: getters of `UnityEvent` may throw. Copied buttons get a new `UnityEvent`.
- Harmony on small or inlined methods and on setters of structs does not work reliably: patch the caller, or hook the native function.
- BepInEx 6 cannot store `Color` or `Vector2` in its configuration without an own converter.
- MelonLoader 0.5: IMGUI methods have no `params`; write `HarmonyLib.Harmony`; `Info` inside a mod class is the attribute; settings are
  written only by `SaveToFile`; `--melonloader.hideconsole` hides the console.
- An exported function of a native library may be only a few bytes long: a detour over it crashes.

## 7. Test

- **Tell the user before the game starts on their screen.** Better: a hidden copy.
- The rig: a copy of the game (`cp -a --reflink=auto`), an own Proton prefix, a copy of the saves, headless gamescope, no sound
  (`WINEDLLOVERRIDES` with `winepulse.drv,winealsa.drv,wineoss.drv=d`), a small driver mod that plays a script and writes `PASS` and `FAIL` lines,
  and an end by the game's own exit. `tools/rig.sh` in the signalis repository is an example. A game with Steam's copy protection
  needs the running Steam client.
- Saves are written during test runs too. Back them up before, compare after. Never end the game while it loads or saves, and never
  call functions of the title screen directly: that has emptied a save list before.
- Move like a player, no teleporting around. Start long runs in the background.
- Logs: `BepInEx/LogOutput.log`, `MelonLoader/Latest.log`. No error of the mod may be in them.
- What one computer cannot test (multiplayer, a controller, Windows) goes into the reply as untested.

## 8. Speed

- Record the player's input once and play the same ride for every comparison. Standing still says nothing.
- A CSV with the time of each frame: median, 95th and 99th percentile, slowest 1 %, longest frame, collections of the garbage
  collector.
- First find out whether the main thread, the render thread or the graphics card is the limit (half the resolution: no change means
  processor).
- Usual causes: thousands of objects with an `Update` that does nothing, moving mesh colliders, unseen particles, cloth and animators,
  shadows of tiny things, loading in one frame, garbage.

## 9. Package

`make package` checks (name and version valid, description at most 250 characters, icon 256 x 256, versions agree, CHANGELOG has the
version), writes `manifest.json` and zips `dist/<Team>-<Name>-<Version>.zip`. The user uploads it. Pictures on the page need full
addresses. Thunderstore has the category "AI Generated": use it.
