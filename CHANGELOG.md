# Changelog

## Unreleased

- Settings: a button resets the screenshot shortcut to `PrintScreen`.
- Fixed: pressing `PrintScreen` in the settings now records it as the shortcut.

## 0.6.3

- Screenshot: drag an annotation to move it; `Ctrl+Z` undoes the move too.

## 0.6.1

- Fixed: the launcher no longer shows up in a screenshot taken from it.

## 0.6.0

- Help: `?`, `help` or `ayuda` and `F1` list the pages of the [wiki](https://github.com/Darkvus/zas/wiki); `Enter` opens one in your browser, in Spanish when Zas is. `F1` with a result selected opens the page about it. The footer shows `? Help` when the search box is empty and the tray menu has a *Help* item.
- Emoji and symbols: `emoji <words>` or `:words` finds emoji, arrows, math, currency and typographic symbols by English or Spanish name, offline. `Enter` copies, `Ctrl+Enter` pastes into the previous window. The bundled names come from the Unicode CLDR annotations (Unicode License v3).
- Fixed: `Ctrl+Enter` copies the path of a file and the address of a web search, as the actions menu (`Ctrl+K`) now lists; Tab no longer opens a web search.
- Conversions in the search box: units (`10 km to mi`, `100 f to c`, `1.5 gb in mb`), dates (`now`, `today + 30 days`, `days until 2027-01-01`, `unix 1700000000`) and, only if you turn on `currency_rates` (off by default), currencies (`20 usd to eur`) from the European Central Bank's daily rates, fetched with `curl.exe` and cached for 24 hours. This is the only network request besides the update notice. English and Spanish.
- Snippets: `snippets.toml` holds texts under keywords; `snip <words>` or a keyword lists them, `Enter` copies the text, `Ctrl+Enter` pastes it into the previous window. Placeholders `{date}`, `{time}` and `{clipboard}`. A *Snippets file* command opens the file, created with an example.
- Preview pane: the selected project (path, branch, changes, last 5 commits, README), file (size, date, first 40 lines of text) or clipboard entry (full text) shows beside the list. `Ctrl+I` toggles it; `preview = false` in `settings.toml` turns it off.
- Themes: `theme` (`system`, `light`, `dark`), `accent` (`#RRGGBB`) and `backdrop` (`solid`, `mica`, `acrylic`) in `settings.toml` and in the settings window. An unreadable accent is ignored and reported.
- Visual polish: a quick opening animation (off with reduced motion), a smoother selection, clearer headings, and a footer with the actions of the selected result and their shortcuts. A friendlier message when nothing matches.
- Actions menu: `Ctrl+K` lists every action of the selected result with its shortcut; type to filter, `Enter` runs, `Esc` closes the menu.
- Window switcher: `win` / `win chrome` brings an open window to the front.
- System commands: `lock`, `sleep`, `restart`, `shutdown`, `sign out`, `empty recycle bin` (these ask to confirm) and `ip`.
- Web searches: `g`, `gh`, `yt`, `so`, `maps`, `wiki`, and your own keywords in `settings.toml` (`quick_links`).
- Update notice, off by default: once a day asks GitHub for the latest release and tells you when there is a newer one. Turn it on in the settings or the tray.
- Clipboard history: `clip` finds what you copied (memory only, off with `clipboard_history = false`).
- Screenshot: click a window to select it, `R` repeats the last area, a 5 second delay, and all screens to the clipboard.
- Screenshot: `Ctrl+Shift+S` shows the saved file, `Ctrl+P` copies its path, `Ctrl+L` copies its WSL path; a settings button opens the Windows keyboard settings.
- Screenshot: highlighter, pixelate, numbered steps, text and three thicknesses.
- Projects in Windows folders (`windows_project_roots`) next to the WSL ones.
- `code <project>`: choose VS Code in WSL (Remote WSL) or VS Code for Windows, in a new window. `Alt+Enter` on a project opens the Windows one.

## 0.5.0

- File search: `file report`, through Everything (`es.exe`).

## 0.4.0

- Calculator in the search box.
- Results you pick often and lately rank higher (stored locally).

## 0.3.0

- WSL projects with their git state, opened in VS Code, Windows Terminal or Claude Code.
- `port 8000`: see and stop what listens on a port, in Windows or WSL.

## 0.2.0

- Script commands: add your own commands as folders with a `command.toml` (see `docs/COMMANDS.md` and `examples/`).
- Built-in commands and grouped results.
- Settings window with shortcut capture.
- Application icons in results.
- Clipboard, editor and screen helpers.

## 0.1.0

- First tagged release: keyboard launcher that opens applications with Win+Space. English and Spanish.
