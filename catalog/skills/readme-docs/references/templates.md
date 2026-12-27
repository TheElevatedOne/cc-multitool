# Templates

Delete every section that has nothing true to say. Leave no placeholder in.

## Application, command-line tool or library

````md
# <name>

<badges, if any>

<p align="center"><img src="data/<name>.svg" alt="Icon of <name>" width="128"></p>

<One sentence: what it is, what it does, for whom.> <One sentence: the main difference or limit.>

![<what the picture shows>](docs/screenshots/main.png)

## Features

- **<property>**: <fact or number>

## Installation

### Arch Linux

```sh
yay -S <name>-bin      # or <name>-git, built from the source
```

### Other systems

```sh
<the shortest way>
```

## Usage

```
<the real --help output>
```

```sh
<name> --flag value    # what this does
```

## Configuration

`~/.config/<name>/config.toml`. It is optional; every value has a default.

| Key | Default | Description |
|---|---|---|
| `key` | `value` | ... |

## Building

Needs `...`.

```sh
make && sudo make install
```

## Known problems

- <what does not work, what nobody has tried>

## License

<licence>, see [LICENSE](LICENSE).
````

## Page of a mod

````md
# <Name>

<Who needs it: **only the host** | **everybody** | **only you**. Can players without it join?>

<What bothers in the game, and what the mod changes, in one or two sentences.>

![<what the picture shows>](https://raw.githubusercontent.com/<owner>/<repo>/refs/heads/main/docs/<picture>.png)

## How to use it

1. ...

## Settings

In the game under **<path in the menu>**, or in `<file>` (made at the first start).

| Setting | Default | Description |
|---|---|---|
| `Key` | `false` | ... |

## Works with

- Needs: ...
- Conflicts with: <mod> (<why, what to do>)

## Problems

Open an issue at <address> and attach `<log file>`.
````

## CHANGELOG.md

```md
## 1.2.0

- Added: <what the user can do now>.
- Changed: <what is different, with the setting if there is one>.
- Fixed: <what the user saw before>.
```
