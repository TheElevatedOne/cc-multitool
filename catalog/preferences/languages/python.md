---
title: Python
summary: Standard library first, a virtual environment per project
load: on-demand
when: writing, changing or running Python code
paths: "*.py, pyproject.toml, requirements*.txt"
commands: pip, pip3, uv, pytest
order: 50
---
# Python

- The standard library first. Another package only when it saves real work, with a fixed version.
- Never install into the system: a virtual environment in the project (`.venv`, ignored by git).
- Scripts have `argparse` with help texts, use `pathlib`, and call programs with a list of arguments and `check=True`, not
  through a shell.
- Files from others are data: read them with `python3 -I`, and not from inside their folder.
- No bare `except`. An error says which file or address it was about.
- A long job shows how far it is and can go on after it was stopped.
