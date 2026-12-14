# Zas ⚡

**English** · [Español](README.es.md)

A keyboard launcher for Windows developers who work with WSL. *¡Zas!* is the
Spanish for something happening in a flash.

![Zas: apps, a sum, WSL projects, ports and files from one box](docs/demo.gif)

The demo is rendered from the real interface with made-up data.

**Help:** the [wiki](https://github.com/Darkvus/zas/wiki) has a page for every feature, in
English and Spanish. In the launcher, type `?`, `help` or `ayuda` (or press `F1`) for the
list of pages; `Enter` opens one in your browser. `F1` with a result selected opens the
page about that kind of result. The tray menu has a *Help* item too.

## Install

Download `zas-v0.6.1-windows-x64.exe` from the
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
the owner is unknown). Projects are searched under `~/proyectos` and `~/projects`
inside each distribution; change `project_roots` in the settings file.

Git repositories in Windows folders are listed too, searched under
`%USERPROFILE%\proyectos`, `%USERPROFILE%\projects` and `%USERPROFILE%\source\repos`
(two levels deep); change `windows_project_roots` in the settings file. They open
with VS Code for Windows, Windows Terminal and Claude Code, and need `git` on the
`PATH` for their branch.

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
## Clipboard history

Type `clip` to see what you copied lately, `clip token` to filter it. `Enter` copies the
chosen text again; `clip clear` forgets everything. The history lives in memory only:
nothing is written to disk and it is gone when Zas quits. It keeps the last 50 texts
(not longer than 20,000 characters) and skips what password managers mark as private.
Set `clipboard_history = false` in the settings file to turn it off.

## Snippets

Texts you type often live in `%APPDATA%\Zas\snippets.toml`, next to the settings. Type
`snip` to list them, `snip sign` to narrow the list, or just the keyword of one (`sig`).
`Enter` copies the text and shows "Copied"; `Ctrl+Enter` copies it and pastes it into
the window you were using. Find *Snippets file* (type `snippets`) to open the file; Zas
creates it with a commented example the first time. It is read again every time the
launcher opens.

```toml
[[snippets]]
keyword = "sig"
name = "Email signature"
text = """
Kind regards,
Ana
"""

[[snippets]]
keyword = "today"
name = "Today's date"
text = "{date} {time}"
```

In `text`, `{date}` becomes `2026-03-07`, `{time}` becomes `09:05` and `{clipboard}`
becomes what is on the clipboard. Any other braces stay as they are. The preview pane
shows the text as it will be inserted. A keyword has one word and each keyword is used
once (the first wins); a snippet that is not valid, or a file that is not valid TOML,
shows a "Check your snippets file" result that opens the file. `Ctrl+Enter` sends
`Ctrl+V` to the window that gets the focus back, so it does not work in programs that
run as administrator; the text is then still on the clipboard. See
[`examples/snippets.toml`](examples/snippets.toml).

## Emoji and symbols

Type `emoji heart` or `:heart` to find emoji and symbols (arrows, math, currency, `—`, `…`,
`™`, `©`, `⌘`, `⌥`, `⇧`) by name, in English or Spanish (`:corazón`, `:flecha`). `Enter`
copies the glyph; `Ctrl+Enter` copies it and pastes it into the window you were using. The
ones you pick often move up. The names (about 2,000 symbols) are bundled with the app and
come from the Unicode CLDR annotations, so nothing is downloaded.

## Preview

When the selected result is a project, a file or a clipboard entry, a pane beside the
list shows what it is: for a project its path, branch, whether it has uncommitted
changes, the last 5 commits and the top of its README; for a file its size, date and
the first 40 lines if it is text (binary files show no content); for a clipboard entry
or a snippet its full text. `Ctrl+I` turns the pane off and on, and the footer shows the shortcut.
The window is wider while the list has something to preview. Git runs with fixed
arguments and without a shell (through `wsl.exe` for WSL projects), and files are only
read, never more than their first 16 KB. Turn the pane off for good with
`preview = false` in the settings file.

## System commands

Type `lock`, `sleep`, `restart`, `shutdown`, `sign out` or `empty recycle bin`. Locking
and sleeping happen on `Enter`. The others only type `confirm restart` (or the like) in
the box: you have to press `Enter` a second time, so a stray key cannot restart the PC.
`ip` shows the address your PC uses on the network and `Enter` copies it (nothing is sent).

## Window switcher

`win` lists the open windows and `win chrome` filters them by title. `Enter` brings the
chosen one to the front, restoring it if it was minimised. Windows on other virtual
desktops are not listed.

## Calculator and ranking

Type a sum such as `2*(3+4)` or `sqrt(16)+2` and `Enter` copies the answer. Zas reads
the text itself; nothing is evaluated by a shell. Operators: `+ - * / % ^`, brackets,
`pi`, `e`, and `sqrt abs round floor ceil sin cos tan ln log`.

What you pick often and lately moves up. The counts stay in `%APPDATA%\Zas\usage.json`.

## Conversions

Type a conversion and `Enter` copies the answer with its unit. It works offline except
for currencies (below).

| Type | Answer |
|------|--------|
| `10 km to mi`, `5 kg in lb`, `100 f to c`, `1.5 gb in mb` | units of length, mass, volume, temperature, data (`KB` is 1000 bytes, `KiB` is 1024), time and speed |
| `today + 30 days`, `now - 2 weeks`, `now + 3 hours` | a date or the time, moved by days, weeks, months or years (hours and minutes after `now`) |
| `days until 2027-01-01`, `days since 2026-01-01` | the days to or from a date (`YYYY-MM-DD`) |
| `unix 1700000000`, `1700000000 to date` | a Unix timestamp as a UTC date (milliseconds are recognised) |
| `20 usd to eur` | currencies, once you turn them on |

`in`, `en` and `a` work like `to`, the Spanish words work too (`hoy + 30 días`,
`días hasta 2027-01-01`, `2 libras en onzas`), and `1,5` is read as `1.5`.

### Currencies (off by default)

Exchange rates need the network, so they are off until you set `currency_rates = true`
in `settings.toml` or tick *Currency rates* in the settings. Until then, `20 usd to eur`
shows a result that explains this and opens the settings. When it is on, Zas downloads
the European Central Bank's daily reference rates
(`https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml`, through `curl.exe`)
and saves them in `%LOCALAPPDATA%\Zas\ecb-rates.xml`; it asks again only when the
file is more than 24 hours old, and an old file is still used if the download fails.
The rates are the ECB's reference rates for the day shown in the result, not a live
market price. Zas knows the 30 currencies the ECB publishes, plus the euro.

## Use

| Key | Action |
|-----|--------|
| `Win+Space` | Open or close |
| `↑` `↓` | Move |
| `Enter` | Launch |
| `Esc` | Close |
| `F1` | Help for the selected result, or the list of help pages |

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
theme = "system"    # or "light", "dark"
accent = "#5b4cdb"  # optional, #RRGGBB; one that cannot be read is ignored and reported
backdrop = "solid"  # or "mica", "acrylic" (Windows 11 draws Mica; Acrylic needs Windows 10 or later)
preview = true     # Ctrl+I turns the preview pane off and on
```

`theme` follows the Windows light or dark mode unless you choose one. `accent` colours
the selection and the buttons, and Zas picks the text colour that reads best on it.
`mica` and `acrylic` let the desktop show through the launcher; if Windows cannot draw
the effect, the panel stays solid. The settings window has all three.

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

No telemetry. Zas makes no network request unless you turn on one of two settings, both
off by default:

- *Check for updates*: once a day it asks the public GitHub API for the latest release
  and tells you if there is a newer one. It sends nothing about you and never installs
  anything; GitHub sees your IP address, as with any download.
- *Currency rates* (`currency_rates`): once a day it downloads the European Central Bank's
  daily exchange rates file, so that `20 usd to eur` works. Nothing you type is sent; the
  ECB sees your IP address. Units and dates never use the network.

Those two are the only network requests Zas makes, both through `curl.exe`.
The `Scoop` and `winget` packages update with their own commands.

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
want, annotate it if you like (pen, line, arrow, rectangle, highlighter, pixelate to
hide a token or an email, numbered steps, text; three thicknesses; drag one to move it), then `Enter` copies it and `Ctrl+S` saves a PNG in
`Pictures\Zas`. `Esc` cancels. Nothing is uploaded.

Click a window instead of dragging to select exactly that window, and press `R` to
repeat the last area. Type `timer` in the launcher (or use the tray menu) to capture
after 5 seconds, which catches menus and tooltips, and `all screens` to copy a picture
of every screen to the clipboard.

More ways to save: `Ctrl+Shift+S` also shows the file in Explorer, `Ctrl+P` copies its
path, and `Ctrl+L` copies the path as WSL sees it (`/mnt/c/Users/...`), ready to paste
into a Linux terminal or into Claude Code. The settings window has a button that opens
the Windows keyboard settings, where `PrintScreen` can be taken from the Snipping Tool.

Windows 11 gives `PrintScreen` to the Snipping Tool by default. Turn that off in
*Settings, Accessibility, Keyboard*, or pick another shortcut in `settings.toml`:

```toml
capture_hotkey = "Ctrl+Shift+S"   # empty turns the screenshot off
```
