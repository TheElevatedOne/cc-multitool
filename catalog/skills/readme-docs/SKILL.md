---
name: readme-docs
description: Write, rewrite or review a README.md or other documentation of a project (mod page, CHANGELOG.md, INSTALL.md, docs/*.md, configuration or command-line reference). Based on what the most-starred GitHub projects and the most-downloaded mods do. Use whenever a task creates or changes a README or a document, or when the user asks for documentation, a mod page, a changelog or "write it up".
title: READMEs and documentation
summary: What good projects do in their README, with templates for apps, tools, libraries and mods
---

# READMEs and documentation

Templates to fill in are in [references/templates.md](references/templates.md). Look at the README of the user's closest
project first and keep its order and tone. Change only the files the user named, and add no documents or badges nobody
asked for.

## What good READMEs do

From a reading of 48 of the most-starred software projects on GitHub and the 100 most-downloaded mods of one game.

1. **What it is, in one sentence, right below the title**: the kind of thing, what it does, for whom. "A cat(1) clone with
   wings", "Run your GitHub Actions locally!". No "Welcome to", no history.
2. **Warnings above everything else** if they change what the reader does (`> [!WARNING]`, `> [!IMPORTANT]`): replaced by
   something else, only these downloads are official, not tried on Windows.
3. **Show it early**: a screenshot, or the smallest example with input and output.
4. **Four to eight points** as `**property**: one clause of evidence`. Each has a number, a link or a fact, not an adjective.
5. **Requirements before the installation**, with versions.
6. **Install commands that can be copied**, by system or package manager, the easiest first, with the shell named in the
   fence. A script that is piped into a shell: say what it does.
7. **From the installation to a first success in a few commands.** The full reference is `--help`, a man page or `docs/`.
8. **Configuration is a place and a table**: where the file is, whether the program makes it, then key, default, description.
9. **Length fits the project**: a big one links to its documentation, a small tool has the whole manual in the README.
10. **A table of contents** from about 150 lines or 6 sections on.
11. **Users and developers** get different sections when both read it.
12. **Where to ask and where to report bugs**, with what a report needs (version, log file, steps).
13. **Honest limits**: what does not work, what nobody has tried, what it is slower at.
14. **The licence** as one line with a link, at the end.

## Markdown

- One H1, `##` for sections, `###` below them. No bold text as a heading.
- Every code fence has a language. Commands and their output are in separate fences. `<kbd>` for keys.
- Every picture has a text that says what it shows.
- At most five badges, and only those that help to decide: build, version, package, licence.
- `<details>` for long optional parts, with an empty line after `<summary>`.
- HTML only for centring, `<picture>`, `<details>` and the width of a picture.

## Language

- Present tense, "you", imperative in steps, short paragraphs.
- One name for one thing, written as the user sees it: `--flag`, **Settings → Display → Scale**.
- Numbers instead of adjectives. No "blazing", no "revolutionary", no emoji headings.
- The README changes in the same commit as the program. A short one that is right beats a long one that is not.

## Mistakes seen often

- Sponsors above the description; pictures without a word of text; the whole changelog in the README; entries such as
  "Fixes."; a joke where known problems should be.

## Mod pages

- The first lines say **who needs it**: only the host, everybody, only you. Then what it changes in the game.
- A library says that it does nothing on its own, and gives developers its ID, the dependency line and one small example.
- The settings file, when it appears, and a table of keys. Whether the settings are also in the game's menu.
- Works with, conflicts with, needs which expansion.
- Credits by role, also for models, icons, sounds and translations.
- Pictures with full addresses: mod sites do not resolve relative ones.
- The page on the mod site has no build instructions. They are in the README on GitHub.
- Nexus Mods takes BBCode (`[size=4][b]Title[/b][/size]`, `[list]`), Thunderstore takes Markdown.

## Other documents

- **CHANGELOG.md**: `## x.y.z`, newest first, from the reader's point of view: Added, Changed, Fixed, Removed. For a fix, what
  it was like before.
- **INSTALL.md, docs/TOPIC.md**: one topic per file, linked from the README.
- **Command-line reference**: the real `--help` output, then examples.
- **Protocol or file format**: tables with offset, size, field, notes, and one annotated example in hex.

## Before you hand it over

- [ ] The first three lines say what it is, for whom, and what it needs.
- [ ] Every command was run or copied from the build files. Every path, key and default is the one in the code.
- [ ] Links and pictures exist.
- [ ] No empty section, no "TODO", nothing invented.
