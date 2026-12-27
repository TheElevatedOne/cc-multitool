---
name: pause-work
description: Write down where the work stands so that another session, or this one after a break, can go on without loss, and take up such work again. Use when a usage limit or a hook asks to pause, when the user says "pause", "stop for now", "save your state", "I have to restart", "continue where you left off" or "read from memory and work".
title: Pause and take up work
summary: Leaves the project so that any session can go on, and picks it up again
---

# Pause and take up work

## Pause

1. Start nothing new. Bring the file you are in to a state that builds, or put it back.
2. Stop what you started: servers, emulators, games, watchers, background commands. By process id.
3. Commit finished work the way the user's preferences say. Unfinished changes stay in the working tree; say so in the
   notes.
4. Write the state to the project's `.claude/memory.md`, or if the project has none to `PROGRESS.md` in the session's
   scratch folder:
   - **Goal**, in the user's words, and what they decided on the way
   - **Done**, with commit
   - **Now**: the step you are in, the files, what is half finished
   - **Next**: the next three to five steps, concrete enough to start at once
   - **Found out**: causes, dead ends, commands that work, numbers
   - **Not tested**, **open questions**, what still runs and how to stop it
5. Tell the user in one line where it stands, and end the turn. If a hook wakes the session after a limit, it goes on by
   itself.

## Take it up

1. Read the notes and the project's instructions, then `git status` and `git log -5`: they show what changed since.
2. Look whether another session works on it (changes that are not yours, minutes old). Then do not touch those files.
3. Build once, to know that the start is good.
4. Go on with the first open step. Do not start over, do not repeat finished checks, do not ask what to do next.
