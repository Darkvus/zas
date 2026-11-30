# Zas ⚡

**English** · [Español](README.es.md)

A keyboard launcher for Windows developers who work with WSL. *¡Zas!* is the
Spanish for something happening in a flash.

## Status

Early development. Today Zas opens applications. The WSL features that give it a
reason to exist come next:

| Phase | Content | State |
|-------|---------|-------|
| 1 | Open applications | Done |
| 2 | Ranking by use, calculator, file search | Planned |
| 3 | WSL projects with their git state, ports | Next |
| 4 | Your own commands, as scripts that return JSON | Planned |

The full scope is in [docs/SPEC.md](docs/SPEC.md).

## Use

| Key | Action |
|-----|--------|
| `Win+Space` | Open or close |
| `↑` `↓` | Move |
| `Enter` | Launch |
| `Esc` | Close |

The tray icon opens the launcher and the settings file, changes the language,
turns on "Start with Windows" (off by default) and quits.

Zas speaks English and Spanish and follows the Windows display language unless you
choose one.

Settings live in `%APPDATA%\Zas\settings.toml`. Edits to the file apply on the
next start:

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

There are no published binaries yet. You need [Bun](https://bun.sh) 1.4, Rust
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
