# Changelog

## 0.2.0

- Added: *Opus when Fable is used up*. When the weekly limit of Fable is reached, Opus goes on at max effort in the middle
  of the work, until the reset. On in the profiles *Recommended* and *TheElevatedOne*; asks first when usage credits are
  switched on.
- Added: `/helpers`. After `/helpers on` a session splits its work with up to 3 helpers in that project. No profile has it,
  and the Pro, Free and unknown plans are asked before it is installed.
- Changed: plugins that need a newer Claude Code wait for it, instead of failing. `cc-multitool update` adds them later.
- Fixed: `cc-multitool update` gives Claude Code the new version of a plugin that is on. It kept the old one before.
- Fixed: `cc-multitool uninstall` no longer ends with "New sessions of Claude Code use it".
- Fixed: `/clean` declares what it remembers, as the check of newer Claude Code versions wants it.

## 0.1.0

The first version.

- Added: a menu to pick how Claude Code should work, with profiles, your details, the text of every entry, search, and
  a list of all changes before anything is done. The same goes without a terminal: `cc-multitool install --profile
  recommended --yes`.
- Added: 63 preferences as single files in `~/.claude/claude.d/`. `CLAUDE.md` links those that are switched on, read
  either in every session or only before the work they are for. Files of your own appear in the menu too.
- Added: hooks without scripts: the weekly and the 5-hour limit (a session pauses and goes on by itself after the
  reset), reminders in long sessions, fresh rules in resumed sessions, preferences when they are needed, project
  memory, GitHub only through `gh`, phone messages on the desktop, clean temporary files, MCP servers from one file,
  trusted projects, and a status line.
- Added: 12 settings of Claude Code, the commands `/info` and `/clean`, and 12 skills, among them mods for Unity,
  Unreal and other engines, releases, READMEs and Arch packages.
- Added: installs CC Manager and cc-hw without root and without questions.
- Added: `split` takes an existing `CLAUDE.md` apart into such files, `new` writes one, `prompts` lists what you have
  asked Claude for, `save` and `install --config` move everything to another computer.
- Added: a backup before every change, `restore`, and `uninstall`, which leaves what is yours.
