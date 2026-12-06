# Zas ⚡

**English** · [Español](README.es.md)

A keyboard launcher for Windows developers who work with WSL. *¡Zas!* is the
Spanish for something happening in a flash.

![Zas: apps, a sum, WSL projects, ports and files from one box](docs/demo.gif)

The demo is rendered from the real interface with made-up data.

## Install

Download `zas-v0.5.0-windows-x64.exe` from the
[latest release](https://github.com/Darkvus/zas/releases/latest), check it against
`SHA256SUMS.txt`, and run it. There is no installer; Zas lives in the tray.
The file is not code-signed yet, so SmartScreen may ask you to confirm.

With [Scoop](https://scoop.sh): `scoop install https://raw.githubusercontent.com/Darkvus/zas/main/packaging/scoop/zas.json`

## Status

Early development, but every phase below works. Zas started as an application launcher;
the WSL features are what give it a reason to exist:

| Phase | Content | State |
|-------|---------|-------|
| 1 | Open applications | Done |
| 2 | Ranking by use, calculator, file search | Done (file search needs Everything) |
| 3 | WSL projects with their git state, ports | Done, to be checked by hand on more PCs |
| 4 | Your own commands, as scripts of any type that return JSON | Done, see [docs/COMMANDS.md](docs/COMMANDS.md) |
| 5 | Screenshot: select, annotate, copy or save (no upload) | Done |

The full scope is in [docs/SPEC.md](docs/SPEC.md).

## WSL projects and ports

Type part of a project's name: Zas lists the git repositories of your WSL
distributions with their branch and a `●` when there are uncommitted changes.

| Key | Opens |
|-----|-------|
| `Enter` | VS Code, attached to the distribution (Remote WSL) |
| `Ctrl+Enter` | A Windows Terminal tab in the folder |
| `Shift+Enter` | Claude Code in a Windows Terminal tab |
| `Alt+Enter` | VS Code for Windows, in a new window, on the folder through `\\wsl.localhost` |

Type `code zas` (or `vscode zas`) to get two results per project, `zas (WSL)` and
`zas (Windows)`, and choose which VS Code opens. The Windows one needs `code` on the
`PATH` (the VS Code installer does that) and refuses folder names with characters
that `cmd` reads as syntax (`& | ^ % " < > ! ( )`).

Type `port 8000` to see what listens on it, in Windows or in WSL. `Enter` opens
`http://localhost:8000`; a second result stops the process (it is never offered when
the owner is unknown). Projects are searched under `~/proyectos` and `~/projects`;
change `project_roots` in the settings file.

## File search

Type `file report` to find files with [Everything](https://www.voidtools.com/) (the
`es.exe` command-line client has to be installed too). `Enter` opens the file and the
alternative action copies its path. Without Everything, Zas shows a single result that
opens the download page. Words that start with `-` or `/` are ignored, so they cannot
act as switches of the client.

## Web searches

`g rust traits` opens a Google search, `gh zas` a GitHub one, `yt lofi` YouTube; `so`,
`maps` and `wiki` are there too. `Enter` opens the address in your browser and the
alternative action copies it. Add or change keywords in `settings.toml` (restart Zas to
apply them):

```toml
[[quick_links]]
keyword = "d"
name = "docs.rs"
url = "https://docs.rs/{}"
```

`{}` is replaced by what you typed, encoded for a URL. Only `http` and `https`
addresses with exactly one `{}` are accepted. A keyword alone (`g`) still searches apps.

## System commands

Type `lock`, `sleep`, `restart`, `shutdown`, `sign out` or `empty recycle bin`. Locking
and sleeping happen on `Enter`. The others only type `confirm restart` (or the like) in
the box: you have to press `Enter` a second time, so a stray key cannot restart the PC.
`ip` shows the address your PC uses on the network and `Enter` copies it (nothing is sent).

## Calculator and ranking

Type a sum such as `2*(3+4)` or `sqrt(16)+2` and `Enter` copies the answer. Zas reads
the text itself; nothing is evaluated by a shell. Operators: `+ - * / % ^`, brackets,
`pi`, `e`, and `sqrt abs round floor ceil sin cos tan ln log`.

What you pick often and lately moves up. The counts stay in `%APPDATA%\Zas\usage.json`.

## Use

| Key | Action |
|-----|--------|
| `Win+Space` | Open or close |
| `↑` `↓` | Move |
| `Enter` | Launch |
| `Esc` | Close |

Applications show their own icons. The settings window (type `settings` in the
launcher, or use the tray icon) changes both shortcuts by recording the keys you
press, the language and "Start with Windows" (off by default).

Zas speaks English and Spanish and follows the Windows display language unless you
choose one.

Settings live in `%APPDATA%\Zas\settings.toml`, which the settings window writes
for you. Edits made by hand apply on the next start:

```toml
hotkey = "Win+Space"
language = "system" # or "en", "es"
```

### About `Win+Space`

Windows reserves this shortcut to switch the input language, so Zas takes it with
a low-level keyboard hook. The hook only looks at the space bar and the modifier
keys; it stores and sends nothing
([source](src-tauri/src/infrastructure/keyboard_hook.rs)). Some security tools are
wary of any keyboard hook.

While Zas runs, `Win+Space` no longer switches the input language, and over a
window that runs as administrator Windows keeps the shortcut for itself. Choose
another shortcut in the settings file if that does not suit you.

## Privacy

No telemetry, and the app makes no network requests.

## Build

To build it yourself (see [Install](#install) for the published binary) you need [Bun](https://bun.sh) 1.4, Rust
(the version in `rust-toolchain.toml`), the Visual Studio C++ build tools and the
WebView2 runtime.

On Windows:

```powershell
bun install
bun run build
cargo build --release -p zas --features custom-protocol
```

The program is `target\release\zas.exe`.

From WSL, with the sources on the Linux side:

```sh
bun install
cargo test                          # core
scripts/windows.sh                  # release build with the Windows toolchain
scripts/windows.sh test -p zas      # tests that need Windows
```

That build is written to `%USERPROFILE%\zas-build\target\release\zas.exe`. Quit
Zas before rebuilding: Windows locks a running executable.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). To add or improve a language, see
[TRANSLATING.md](TRANSLATING.md).

## License

[GPL-3.0](LICENSE).

## Screenshot

Press `PrintScreen` (or *Take a screenshot* in the tray menu), drag over the area you
want, draw on it if you like, then `Enter` copies it and `Ctrl+S` saves a PNG in
`Pictures\Zas`. `Esc` cancels. Nothing is uploaded.

Windows 11 gives `PrintScreen` to the Snipping Tool by default. Turn that off in
*Settings, Accessibility, Keyboard*, or pick another shortcut in `settings.toml`:

```toml
capture_hotkey = "Ctrl+Shift+S"   # empty turns the screenshot off
```
