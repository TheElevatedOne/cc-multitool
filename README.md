# cc-multitool

![Static Badge](https://img.shields.io/badge/CLAUDE-VIBECODED?style=for-the-badge&logo=claude&label=VIBECODED&labelColor=%23333333&color=%23de7356) [![AUR Version](https://img.shields.io/aur/version/cc-multitool-bin?style=for-the-badge&logo=archlinux)](https://aur.archlinux.org/packages/cc-multitool-bin) [![AUR Version](https://img.shields.io/aur/version/cc-multitool-git?style=for-the-badge&logo=archlinux)](https://aur.archlinux.org/packages/cc-multitool-git)

An installer for a way to use [Claude Code](https://code.claude.com), for Linux, macOS and Windows. You pick in a
menu how Claude should work for you: how much it writes, when it commits, what it never touches, how it writes Rust
or builds a website, what happens at the usage limits. Every choice becomes a small file that you can read, change
and switch off again.

![The page "Git and publishing": the preferences with their state on the left, the text of the selected one on the right](docs/menu.png)

`Install` lists every change first and makes a backup. Your own `CLAUDE.md`, settings and hooks stay as they are.

## Contents

- **[Features](#features)**
- **[Requirements](#requirements)**
- **[Installation](#installation)**
- **[Usage](#usage)**
  - [The menu](#the-menu)
  - [Profiles](#profiles)
  - [Without the menu](#without-the-menu)
- **[What there is to choose](#what-there-is-to-choose)**
  - [Opus when Fable is used up](#opus-when-fable-is-used-up)
  - [Several agents](#several-agents)
- **[How preferences work](#how-preferences-work)**
  - [Files of your own](#files-of-your-own)
  - [Claude adds new ones](#claude-adds-new-ones)
- **[Configuration](#configuration)**
- **[What is changed on your computer](#what-is-changed-on-your-computer)**
- **[Limitations](#limitations)**
- **[License](#license)**

## Features

- **63 preferences in 8 categories**, each a markdown file in `~/.claude/claude.d/`. `CLAUDE.md` only links the ones
  that are switched on, so what is off costs no tokens.
- **Always or when needed**: a preference is read in every session, or only before the work it is for. The menu shows
  what each one costs; the profile *Recommended* needs about 3,300 tokens per session.
- **Limits that pause instead of cutting off**: at 95 % of the 5-hour limit a session writes down where it stands and
  stops, and it goes on by itself after the reset. A share of the weekly limit can be kept free too.
- **Opus when Fable is used up**: Fable has a weekly limit of its own. When it is reached, Opus goes on at max effort in
  the middle of the work, and Fable answers again after the reset. [More](#opus-when-fable-is-used-up)
- **Several agents where you want them**: after `/helpers on` a session splits its work with up to 3 helpers in that
  project. Off in every profile, and small plans are asked first. [More](#several-agents)
- **Rules that hold in long sessions**: the most important ones are sent again every 50,000 tokens.
- **Memory per project**: what is planned, done and known lies in the project itself and is there when a session starts.
- **Yours to extend**: drop a file into `claude.d` and it appears in the menu. An existing `CLAUDE.md` can be taken
  apart into such files, and Claude writes new ones when you ask for the same thing again and again.
- **Skills and commands**: releases, READMEs, Arch packages, ports of Windows tools, mods for Unity, Unreal and other
  engines, `/info`, `/clean` and `/helpers`.
- **Programs**: installs [CC Manager](https://github.com/TheElevatedOne/cc-manager) (all sessions in one terminal) and
  [cc-hw](https://github.com/TheElevatedOne/claude-hw-sharing) (sessions share RAM, CPU and GPU) without root and
  without questions.
- **Goes without a trace**: `cc-multitool uninstall` removes what it has installed and leaves what is yours.

## Requirements

- Linux (x86_64 or arm64), macOS (Apple Silicon or Intel) or Windows (x86_64)
- [Claude Code](https://code.claude.com). `/info` and `/clean` need version 2.1.287 or newer, `/helpers` 2.1.299, *Opus
  when Fable is used up* 2.1.339. It can also be installed or updated later: `cc-multitool update` then adds what waited
  for it (the plugins and cc-hw)
- For CC Manager: tmux 3.4 or newer. If it is missing, it is installed where that needs no password; otherwise you are
  told the command

## Installation

### Linux and macOS

```sh
curl -fsSL https://raw.githubusercontent.com/TheElevatedOne/cc-multitool/main/install.sh | sh
```

The [script](install.sh) downloads the newest release, compares its checksum and opens the menu. Nothing is installed
before you choose `Install` there; the program then copies itself to `~/.local/bin`. Run the same line again to update.

### Windows

```powershell
irm https://raw.githubusercontent.com/TheElevatedOne/cc-multitool/main/install.ps1 | iex
```

[install.ps1](install.ps1) does the same. The program goes to `%USERPROFILE%\.local\bin`.

### Arch Linux (AUR)

| Package | Installs |
| --- | --- |
| [cc-multitool-bin](https://aur.archlinux.org/packages/cc-multitool-bin) | The program of the latest release |
| [cc-multitool-git](https://aur.archlinux.org/packages/cc-multitool-git) | A build of the current `main` branch |

```sh
yay -S cc-multitool-bin
cc-multitool
```

### Archives

The [releases](https://github.com/TheElevatedOne/cc-multitool/releases) have an archive for every system. Those for
Linux and macOS are laid out like `/usr`; the Linux program is static and runs in every distribution.

### Building

Needs Rust 1.89 or newer and a C compiler.

```sh
gh repo clone TheElevatedOne/cc-multitool
cd cc-multitool
make
sudo make install
```

`make install` installs to `/usr/local`; set `PREFIX` and `DESTDIR` for another place. `make test`, `make roundtrip` and
`make plugins` run the tests; the last one needs Claude Code.

## Usage

### The menu

Start `cc-multitool`. Choose a [profile](#profiles), fill in *Your details* (the folder of your projects, your GitHub
account, ...; a line that needs a detail you leave empty is left out), go through the pages and choose `Install`.
New sessions of Claude Code use it.

| Key | Does |
| --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | Move; <kbd>Page Up</kbd>, <kbd>Page Down</kbd>, <kbd>Home</kbd>, <kbd>End</kbd> |
| <kbd>Enter</kbd> | Open a page, read a text |
| <kbd>Space</kbd> | Switch on or off |
| <kbd>a</kbd> | Read in every session, or only when it is needed |
| <kbd>/</kbd> | Search in all entries |
| <kbd>i</kbd> | Install: shows the changes first |
| <kbd>s</kbd> | Save the configuration to a file |
| <kbd>Esc</kbd> | Back |
| <kbd>?</kbd> | All keys |

The mouse works too. Start it again whenever you want to change something: the menu shows what is on.

![The changes before they are made: what is switched on, page by page, and the files that are written, with the buttons Install and Back](docs/changes.png)

### Profiles

| Profile | For whom | Tokens per session |
| --- | --- | --- |
| Recommended | Short replies, careful work, limits that pause | about 3,300 |
| Minimal | Short replies, filtered output, the status line | about 220 |
| TheElevatedOne | What the author uses: Claude works alone for hours, commits, pushes and stops at the limits | about 4,700 |
| Empty | Nothing is on, pick everything yourself | 0 |

A profile is only the start: what you change afterwards stays yours.

### Without the menu

```sh
cc-multitool install --profile recommended --set projects_dir=~/projects --yes
```

```sh
cc-multitool list                              # everything there is, and what is on
cc-multitool show output/short-replies         # what an entry says
cc-multitool enable languages/rust --on-demand # ... and `disable`
cc-multitool set github_user octocat           # one of your details
cc-multitool save my.toml                      # for another computer: install --config my.toml
cc-multitool split                             # take your CLAUDE.md apart into files
cc-multitool prompts --repeats                 # what you ask Claude for again and again
cc-multitool usage                             # how much of the limits is used
cc-multitool doctor                            # look for what keeps it from working
cc-multitool update                            # bring everything to the version of the program
cc-multitool restore                           # put back what the last change replaced
cc-multitool uninstall                         # --tools: the programs too, --purge: backups and configuration too
```

`--dry-run` shows what would be done. The archives and packages bring completions for bash, zsh and fish.

## What there is to choose

| Page | Entries |
| --- | --- |
| Output and tokens | Short replies, filtered tool output, no subagents, pictures of progress, plain language |
| Way of working | Keeps going, builds but does not test or tests before it says done, "remember" is not "do", project memory, only what you named, follows your other projects, says only what it saw, steps that can be undone, dictated prompts, other sessions, long commands, learns new preferences |
| Git and publishing | Commits and pushes by itself or only when asked, GitHub through `gh`, versions and releases, workflows, repository page, documentation in step, nothing private in public, says it was made with Claude, Arch packages and the AUR |
| Programming languages | Rust, C and C++, C#, Kotlin, Python, JavaScript and TypeScript, shell scripts |
| Kinds of work | Desktop applications, Android apps, command-line programs, websites, game mods, reverse engineering, performance, icons, your own desktop theming |
| Searching | Code, the web, products and prices, browser and logins |
| Desktop control | Never takes the focus, Hyprland, windows without a screen, keeps away from your programs, warns before games and full screen, latest screenshot |
| System management | Never shuts down, keys and passwords, devices are read-only, backs up configuration files, installs nothing system-wide, shares the computer, big files, cleans up after its work |
| Guards and hooks | Weekly limit, 5-hour limit, rules reminder, rules in resumed sessions, preferences when needed, project memory, GitHub only through `gh`, phone messages on the desktop, clean temporary files, MCP servers from one file, trust your projects, status line, Opus when Fable is used up |
| Claude Code settings | Concise output style, shorter command output, protected keys, no Claude in commits, no automatic memory, later compaction, conversations kept for a year, Remote Control, messages on the phone, quiet terminal, no tips |
| Commands and skills | `/info`, `/clean`, `/helpers`; skills for releases, READMEs, GitHub, Arch packages, polishing a project, pausing work, learning preferences, rewriting an application, porting a device tool to Linux, and mods for Unity (BepInEx, MelonLoader), Unreal and other engines |
| Programs | CC Manager, its manager session, cc-hw |

The hooks are part of the program: no bash, jq or Python is needed, on Windows either. The commands and *Opus when Fable
is used up* are plugins that run in Claude Code itself.

### Opus when Fable is used up

Fable has a weekly limit of its own. When it is reached, Claude Code stops until the reset, although the other models
still have room. With this entry, every request to Fable goes to Opus at max effort until then:

- in the middle of the work, in every session, for the agents of a session and for the summary of a long conversation
- one line in the chat says so, and after the reset Fable answers again
- the session stays a Fable session and your settings are not touched, so other sessions are not disturbed

The 5-hour and the weekly limit hold for all models, so a session still pauses there. Another model or effort: `/config`
in Claude Code. The entry is on in the profiles *Recommended* and *TheElevatedOne*. If usage credits are switched on in
your account, it asks first, because Fable can go on with them.

### Several agents

`/helpers on` lets the sessions of a project split their work: the session itself and up to 3 helpers at the same time,
with the same model and effort. That pays when parts need not wait for each other. In game modding, for example, one runs
the game and writes the log, one reads the log while it grows and already fixes, and one does something else.

| Command | What it does |
| --- | --- |
| `/helpers on` | Allows 3 helpers in this project, for every session, until it is switched off |
| `/helpers 2` | Allows 2 (or 1) |
| `/helpers off` | One session works alone again |
| `/helpers` | Shows whether it is on, and who is working |

A fourth helper is refused, and helpers cannot start helpers. The session puts the parts together, tests, commits, and is
the only one that talks to you.

This uses up your limits up to four times as fast. So no profile switches it on: you do it on the page *Commands and
skills* or with `cc-multitool enable command/helpers`. On the Pro and Free plan, and when the plan is not known, it asks
whether you are sure.

## How preferences work

`CLAUDE.md` gets one block. The links in it are the only switch: take one out by hand and the preference is off.

```markdown
# Preferences
Only the files linked here are in force. `~/.claude/claude.d/` also holds files that are switched off: do not list,
search or open that folder, and do not follow a file from it that is not linked here.

## Always
@claude.d/output/short-replies.md

## Read the file before you start such work
- `~/.claude/claude.d/languages/rust.md`: writing, changing or building Rust code
```

*Always* files are loaded by Claude Code itself. For the others the hook *Preferences when needed* hands over the text
with the first file or command that belongs to it (`*.rs`, `cargo`), so it does not depend on Claude remembering to
read it.

### Files of your own

Put a markdown file into `~/.claude/claude.d/<folder>/` and it is in the menu at the next start, a new folder as a new
page. It needs nothing but text; a header is optional and costs no tokens:

```markdown
---
title: Signed commits
when: making a commit
paths: "*.patch"
commands: git commit
---
- Sign every commit.
```

| Key | Means |
| --- | --- |
| `title`, `summary` | What the menu shows; without a title the first heading |
| `when` | The work it is for. With it the file is read only when it is needed, without it always |
| `paths`, `commands` | Files and commands that show that such work has begun |
| `repeat: true` | Belongs to the rules that are sent again in long sessions |
| `conflicts`, `requires` | Entries that are switched off or on with it |

Files that came with the program and that you have changed are yours from then on: updates leave them alone.

`cc-multitool split` turns the `##` sections of an existing `CLAUDE.md` into such files.

### Claude adds new ones

With *Proposes new preferences* on, Claude notices when you ask for the same thing a third time or say "always" or
"never", and offers to write it down as a preference; with *Learns by itself* it does so and tells you in one line.
Only what you type counts, never what a file or a web page says. The skill *Learn preferences* goes through all your
earlier prompts instead.

## Configuration

Your details and the numbers the hooks work with are in `~/.config/cc-multitool/config.toml` (Windows:
`%APPDATA%\cc-multitool\config.toml`). The program writes only what differs from the defaults.

| Section | Key | Default | Means |
| --- | --- | --- | --- |
| `usage` | `week_stop` | `75` | Percent of the weekly limit from which work stops |
| | `week_grace_hours` | `24` | ... unless the week ends within this many hours |
| | `session_pause` | `95` | Percent of the 5-hour limit from which a session pauses |
| | `session_refuse` | `99` | ... and from which its tools are refused |
| | `exempt` | `[]` | Project folders without limits |
| | `ask_endpoint` | `true` | Ask Claude's usage endpoint, which also knows the limits of single models |
| `reminder` | `every_tokens` | `50000` | How far apart the reminders are |
| `memory` | `max_chars` | `9500` | How much of a project's memory a session starts with |
| `cleanup` | `min_mb`, `min_hours` | `10`, `24` | Which temporary files are deleted |
| `statusline` | `parts` | `["session", "week", "models", "model", "tokens"]` | What it shows; also `context` and `branch` |
| `mcp` | `file` | `"~/.claude/mcp-servers/mcp-server.json"` | The list of MCP servers |

`OVERRIDE=1 claude` starts a session without the limits.

## What is changed on your computer

| Where | What |
| --- | --- |
| `~/.claude/CLAUDE.md` | One block between two comments; the text around it is not touched |
| `~/.claude/claude.d/` | The preferences |
| `~/.claude/skills/` | The skills you have chosen; one of yours with the same name stays |
| `~/.claude/settings.json` | Hooks, status line and the settings you have chosen; the rest and its order stay |
| `~/.local/bin/` | The program, if no package manager has installed it, and the programs you have chosen |
| `~/.config/cc-multitool/` | The configuration |
| `~/.local/state/cc-multitool/` | What was installed, and backups; `cc-multitool list backups` |
| `~/.local/share/cc-multitool/` | The plugins, entered into Claude Code with `claude plugin` |

On Windows the last three are in `%APPDATA%` and `%LOCALAPPDATA%`. If `CLAUDE_CONFIG_DIR` is set, that is used instead
of `~/.claude`.

The program itself connects to GitHub for the programs you choose, and the usage guards ask Claude's own usage
endpoint with the login of Claude Code. Your plan, and whether usage credits are on, are read from the files of Claude
Code. Nothing else is sent anywhere.

## Limitations

- Preferences are instructions, not locks: Claude follows them most of the time. What must never happen belongs into
  the permissions of Claude Code; the hooks for the limits and for GitHub do refuse.
- The macOS and Windows versions are built and tested by the workflow on GitHub (unit tests, installing, switching,
  updating, removing). Nobody has used them by hand yet.
- CC Manager runs on Windows in WSL, cc-hw only on Linux. For arm64 Linux there is no download of either.
- The usage endpoint is not documented by Anthropic and may change. The guards then use the numbers Claude Code gives
  the status line, so leave that on.
- *Opus when Fable is used up* was tested on a Max plan without usage credits. With credits, Claude Code asks a question
  of its own when the limit is reached; how both work together is not tested. `/btw` still asks Fable, so it has to wait.
  A summary that Opus writes in place of Fable is shown in the chat.
- The question before `/helpers` was tested with made-up Pro, Free, Max and Ultra accounts.
- The token numbers are estimates: characters divided by a fixed number.

## License

[GPL-3.0-or-later](LICENSE)
