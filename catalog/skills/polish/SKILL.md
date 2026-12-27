---
name: polish
description: Go through a whole project, find and repair its bugs, make it faster and add what is obviously missing, as one long piece of work. Use when the user says "fix all bugs", "polish it", "optimise everything", "add what is missing", "go through the whole project", "make it production ready" or "keep improving it".
title: Polish a project
summary: "One long pass over a project: bugs, speed, missing parts, documentation"
---

# Polish a project

The user wants the project better as a whole, not a list of ideas. Keep working until nothing worthwhile is left or a limit
stops you.

## 1. Know it first

- Notes and instructions of the project, README, CHANGELOG, open issues (`gh issue list`), the last commits.
- Build it. Note warnings, and what the tests say if tests are allowed.
- Read the code in the order in which the program runs. Write down what you find, do not repair yet.

## 2. Make a list and put it in order

1. Loses data, crashes, unsafe.
2. Does not do what the README, the menu or the name promises.
3. Half finished: buttons without a function, settings nobody reads, errors that are swallowed, `TODO`.
4. Slow: measure it, with ten times the usual data.
5. Missing: what every program of this kind has and users will look for.
6. Inconsistent: different words for one thing, different behaviour in similar places.
7. Dead code, copies of the same code, outdated documentation.

Where to look: empty and very large input, no network, no permission, a file that changes meanwhile, unusual characters
and long names, two instances, cancel in the middle, the first start and an update from an older version, small windows,
light and dark, keyboard only, other languages.

Save the list to the project's notes, so that another session can go on.

## 3. Work through it

- One thing at a time: repair the cause and not the symptom, look for the same mistake elsewhere, build, commit.
- A repaired bug gets a test if the project has tests.
- Do not change on the way what people are used to: shortcuts, file formats, names of settings, defaults. What would be
  better but different goes to the notes as a question.
- No new dependency and no new structure only because it is nicer.
- New features only from point 5, small and in the style of the project.
- Speed: numbers before and after.
- Tick off each point in the notes.

## 4. Finish

- Go through the list again, and once more through everything you changed (`git diff <start>`).
- README, CHANGELOG, help and completions are up to date.
- In the end say in a few lines what is better now, what was not tested, and what needs a decision.
