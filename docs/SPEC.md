# Zas: specification

Status: **approved on 2026-11-30**, phases 1 to 5 done (4 and 5 brought forward on 2026-12-02).

## 1. Problem

Developers on Windows who work inside WSL jump between the Start menu, a terminal,
the editor and `netstat`/`ss` to do small things: open a project, check its branch,
find what is holding a port. Zas puts those behind one keyboard shortcut.

It is not meant to beat general launchers (PowerToys Command Palette, Raycast,
Flow Launcher) at everything. The reason to use it is the WSL workflow.

## 2. Goals and non-goals

Goals

- Open an app, a WSL project or a port action without touching the mouse.
- Feel instant.
- Let users add their own commands in any language.

Non-goals for v1

- macOS or Linux desktop support.
- Own file indexer.
- Plugin store, themes, cloud sync, AI features.
- Telemetry, or any network request made by the app itself, other than the update notice (F2.5) and the exchange rates (F2.10), which the user turns on.

## 3. Requirements

### Phase 1: launch apps

| ID | Requirement | Acceptance criteria |
|----|-------------|---------------------|
| F1.1 | Global hotkey toggles the launcher | Default `Win+Space`. Windows reserves it, so it is taken with a keyboard hook; other shortcuts are registered normally. If the shortcut cannot be used, the app says so and lets the user pick another. |
| F1.2 | Window behaviour | Centred on the monitor with the cursor, input focused. `Esc` or losing focus hides it. |
| F1.3 | App search | Lists Start menu and Store apps. Fuzzy match, ignores case and accents. |
| F1.4 | Run | `Enter` launches the selected result, arrows move the selection. |
| F1.5 | Tray icon | Open, settings file, quit. Single instance. |
| F1.6 | Autostart | Off by default, opt-in. |
| F1.7 | Languages | English and Spanish. Follows the Windows display language; the tray or the settings file can fix one. All text comes from `locales/`, shared by the app and the UI. |

### Phase 2: daily use

| ID | Requirement | Acceptance criteria |
|----|-------------|---------------------|
| F2.1 | Ranking by use | Results chosen often and recently move up. Stored locally. |
| F2.2 | Calculator | `2*(3+4)` shows `14`; `Enter` copies it. No `eval`. |
| F2.5 | Update notice | Off by default; the user turns it on in the settings or the tray. Once a day Zas asks the GitHub API for the latest release (through `curl.exe`) and shows "Zas X is available" in the launcher when it is newer. It never downloads or installs anything. |
| F2.3 | File search | `file report`, through Everything's `es.exe`. If it is not installed, show one hint result and nothing else breaks. |
| F2.6 | Web searches | `g rust` opens a search in the browser. Keywords and addresses are configurable (`quick_links`); only `http`/`https`, query URL-encoded. |
| F2.7 | System commands | `lock`, `sleep`, `restart`, `shutdown`, `sign out`, `empty recycle bin`, `ip`. Anything that loses work needs a second `Enter` (`confirm …`). Fixed command lines, no shell. |
| F2.8 | Window switcher | `win <title>` lists open windows (minimised too, not cloaked ones); `Enter` focuses. The UI sends only a result id and the handle is re-checked against the live window list. |
| F2.4 | Clipboard history | `clip` lists the last 50 copies, `clip <text>` filters, `Enter` copies again, `clip clear` forgets. Memory only; texts that password managers mark as private are skipped. |
| F2.9 | Snippets | `snippets.toml` next to `settings.toml` (`keyword`, `name`, `text`). `snip <words>` or a snippet's exact keyword lists matches; `Enter` copies the expanded text, `Ctrl+Enter` copies it and sends `Ctrl+V` once another program has the focus (never into the launcher). Placeholders `{date}` (`YYYY-MM-DD`), `{time}` (`HH:MM`), `{clipboard}`; other braces are literal. The file is created with a commented example and reread on every open; problems show a result that opens the file. |
| F2.10 | Conversions | Offline, in the domain: units (length, mass, volume, temperature, data with `KB` = 1000 and `KiB` = 1024, time, speed) as `10 km to mi` (`to`, `in`, `en`, `a`; comma decimals); dates from an injected clock (`now`, `today + 30 days`, `days until 2027-01-01`, `unix 1700000000` as UTC), in English and Spanish. `Enter` copies the answer. Currencies: `currency_rates = false` by default. When on, Zas fetches the ECB daily XML (`https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml`) through `curl.exe`, caches it in the cache folder for 24 hours (an old file still serves if the download fails) and answers `20 usd to eur`. When off, a currency query shows one result that explains how to enable it and opens the settings. It is the only network request besides F2.5. |
| F2.11 | Emoji and symbols | `emoji <words>` or `:words` (words required; a bare `emoji` lists the first few) lists emoji and symbols whose English or Spanish name or keywords match every word, ignoring case and accents; a name match ranks above a keyword match. `Enter` copies the glyph, `Ctrl+Enter` pastes it (`PasteText`, as for snippets). The table (`crates/zas-core/data/emoji.tsv`, about 2,000 rows, 230 KB) is bundled and generated by `scripts/gen_emoji.py` from Unicode CLDR annotations (en, es) and `emoji-test.txt`, plus a few symbols CLDR lacks (`⌘ ⌥ π ✓ ½`…); skin-tone variants are left out. Data (c) Unicode, Inc., Unicode License v3 (`crates/zas-core/data/UNICODE-LICENSE.txt`). Ranking uses the usual usage counts. |
| F2.12 | Help | `?`, `help` or `ayuda` (with optional words to filter) lists a "Zas help" result and one per wiki page. `Enter` opens the page in the default browser. The address is built in `zas-core` from a fixed table (`HELP_TOPICS`) by topic id; the UI sends only the id, and an id outside the table opens nothing. The page follows the UI language (English pages, or the Spanish pages with their own names such as `Inicio`). `F1` with a result selected opens the page of its kind, otherwise lists the pages; the footer shows `? Help` while the query is empty; the tray menu has *Help*. Opening a page is the browser's request, not the app's: no network request is made by Zas. |

### Phase 3: WSL (the differentiator)

| ID | Requirement | Acceptance criteria |
|----|-------------|---------------------|
| F3.1 | Project discovery | Git repositories under configured roots (default `~/proyectos`, `~/projects`), per distro, depth 2. |
| F3.2 | Git state | Branch and "has uncommitted changes", refreshed in the background. |
| F3.3 | Project actions | Open in VS Code (Remote WSL), Windows Terminal, or Claude Code in a terminal. |
| F3.4 | Ports | `port 8000` shows the owning process (Windows and WSL). Open in browser, or stop it after confirmation. |
| F3.5 | Unknown owner | Ports whose process cannot be identified without elevation (e.g. Docker proxies) are listed, with "stop" disabled. |

### Phase 4: script commands

| ID | Requirement | Acceptance criteria |
|----|-------------|---------------------|
| F4.1 | Definition | A folder per command with a `command.toml`: keyword, script, runtime (`windows` or a WSL distro). Any script type: the program comes from the extension or from `command`. See [COMMANDS.md](COMMANDS.md). |
| F4.2 | Protocol | The query arrives as one process argument. The script prints JSON on stdout. |
| F4.3 | Safety | Never build a shell string from the query. 2 s timeout, 1 MB output limit, previous run killed on new input. |
| F4.4 | Errors | Invalid output or a non-zero exit shows an error result with the reason. |
| F4.5 | Run mode | `mode = "run"` runs the script with the query on `Enter` and shows its output live in the launcher, which stays open while it runs. `Esc` stops it. `show_output = false` runs it on its own instead. No time limit; 1 MB output limit. |
| F4.6 | Keyword | A command is addressed by `keyword␠query`. The keyword alone does not claim the query, so it cannot hide applications. |

Script output, version 1:

```json
{
  "version": 1,
  "items": [
    {
      "title": "Open the latest pull request",
      "subtitle": "my-project",
      "action": { "type": "open_url", "value": "https://example.com" }
    }
  ]
}
```

Allowed actions: `open_url` (http and https only), `copy`, `open_path`.

### Phase 5: screenshot

Local only: nothing is uploaded, in line with the rule that the app makes no network
requests of its own.

| ID | Requirement | Acceptance criteria |
|----|-------------|---------------------|
| F5.1 | Shortcut | `PrintScreen` by default, `capture_hotkey` in the settings file, empty turns it off. Also in the tray menu. If the shortcut cannot be registered, the tray entry still works. |
| F5.2 | Picture first | The screen under the cursor is captured before any Zas window opens, so Zas is never in the picture. The launcher is hidden first if it is open. |
| F5.3 | Selection | Drag to select. The selection can be moved and resized by its handles, shows its size in pixels, and a new drag outside it starts another. |
| F5.7 | Modes | A click on a window selects it; `R` repeats the last area; a 5 second delay (launcher or tray); all screens copied to the clipboard without a window. |
| F5.4 | Annotations | Pen, line, arrow, rectangle, highlighter, pixelate (hides what is under it), numbered steps and text; three thicknesses; six colours; undo. They are clipped to the selection. |
| F5.5 | Output | `Enter` or `Ctrl+C` copies the selection to the clipboard; `Ctrl+S` saves a PNG in `Pictures\Zas` and never overwrites a file; `Esc` closes. |
| F5.6 | Fidelity | The copy and the file are the selected pixels at the screen's own resolution, not scaled. |

Known limits of the screenshot

- Windows 11 gives `PrintScreen` to the Snipping Tool. Turn that off in *Settings, Accessibility, Keyboard*, or choose another `capture_hotkey`.
- The editor works on the screen under the cursor; all screens at once go straight to the clipboard, without annotations.
- Protected video (DRM) is black in the picture, as in every screenshot tool that uses GDI.
- No upload: the screenshot never uses the network.

Known limits of `Win+Space`

- While Zas runs, `Win+Space` no longer switches the input language.
- Over a window that runs as administrator, Windows keeps the shortcut for itself.

## 4. Quality requirements

| ID | Requirement | Target |
|----|-------------|--------|
| Q1 | Hotkey to visible window | under 100 ms (window created once, then hidden) |
| Q2 | Keystroke to app results | under 50 ms with 500 apps |
| Q3 | Slow sources | Never block typing. WSL data is served from cache while it refreshes. |
| Q4 | Idle | No polling while hidden, except a low-frequency app index refresh. |
| Q5 | Privacy | Settings and user data stay in `%APPDATA%\Zas` (the web view keeps its cache in `%LOCALAPPDATA%`). The keyboard hook only examines the space key and the modifiers, and stores nothing. |
| Q6 | Web content | Only bundled assets; strict content security policy. |

Targets are measured, not assumed; each phase ends with the numbers.

## 5. Architecture

```
zas/
  crates/zas-core/      pure Rust, tested on Linux and Windows
    domain/               SearchResult, Action, ranking, matching, script manifest and output
    application/          search use case, SearchSource and ActionRunner traits, script source
    infrastructure/       adapters that need only std (script processes, command folders)
  src-tauri/
    infrastructure/       Start menu, WSL, ports, Everything, scripts, storage
    interface/            Tauri commands, hotkey, tray, window
  src/                    React + TypeScript UI
  locales/                one catalog per language
  docs/
```

Rules

- `domain` imports nothing from `application` or `infrastructure`, and no Tauri or Windows crates.
- Each result source implements `SearchSource`. Adding one does not change the search use case.
- The UI sends a result id to run it. It cannot send commands or paths to execute.
- WSL commands run through `wsl.exe` with separate arguments. Where a login shell is
  required (Claude Code), the command string is a constant.

Stack: Tauri 2, Rust 1.95, React, TypeScript, Vite, Bun. Configuration in one TOML file.

Development: sources live in WSL. The core and the UI build and test there; the
Windows app is compiled with the Windows MSVC toolchain from a copy on an NTFS path.

## 6. Plan

Each step starts with a failing test where the behaviour is testable without Windows.

1. Workspace, core types, matching and ranking order, with tests.
2. Tauri shell: hidden window, hotkey, tray, single instance.
3. App source and launch. UI with keyboard navigation.
4. Windows check of phase 1 and timing for Q1 and Q2.
5. Usage ranking and calculator. File search once the decision in section 7 is made.
6. WSL projects, then ports.
7. Script commands, plus one example written in Python.

## 7. Open decisions

| # | Question | Proposal |
|---|----------|----------|
| D1 | Name | Decided: Zas |
| D2 | Private or open source | Decided: open source, GPL-3.0 |
| D3 | File search depends on Everything being installed | Skip F2.3 until phase 3 is done, then decide |
| D4 | First release scope | Phases 1 and 3; phase 2 and 4 afterwards |

## 8. Phase 4 results (2026-12-02)

Tested with real scripts on one Windows PC, through the same code the app uses:
Python, PowerShell, a batch file and bash in WSL (Ubuntu). The query
`a b & echo "pwned" | é ñ 日本 ^ % !x!` reached Python as one untouched argument; an
empty query reached `wsl.exe` as an empty argument. Timeout, output limit,
cancellation and the process tree are tested on Linux (`sh`) and Windows (`cmd`).

## 9. Phase 5 results (2026-12-02)

Driven on a real Windows PC with simulated keys and mouse, and the screen
photographed: the window opens over the second monitor only, shows the picture dimmed,
a drag gives a `1000 × 350` selection with its tool bar, and a rectangle and a pen
stroke end up in the saved PNG, which is exactly 1000 x 350. `Enter` put a 400 x 300
picture on the clipboard with the right colours, `Esc` closed the window, and a second
screenshot worked afterwards. Idle memory with both windows created: 37 MB.
Colour order and row padding of the clipboard bitmap are unit tested.

## 10. Phase 1 results (2026-12-01)

Measured on one Windows PC (two 2560x1440 screens) with simulated key presses.

| Target | Result |
|--------|--------|
| Q1 hotkey to visible window | median 31.7 ms, maximum 32.5 ms (10 presses) |
| Q2 search with 500 apps | 0.39 ms per query (release build, core only) |
| Q4 idle | 0 s of CPU over 10 s, app process only |

Checked in the running app: F1.1 to F1.5, F1.6 only as "off by default", and F1.7
except for the tray language menu.

Still to check by hand: a physical keyboard, the tray menu entries (including the
language menu) and turning autostart on.
