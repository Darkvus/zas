# Contributing to Zas

Thanks for helping. Issues and pull requests may be written in English or Spanish;
code, comments and commit messages are in English.

## Pick the shortest path

- **Bug fix or documentation:** open a pull request. No prior approval needed.
- **Translation:** see [TRANSLATING.md](TRANSLATING.md).
- **New feature or change of behaviour:** open an issue first and agree on the
  scope. Check [docs/SPEC.md](docs/SPEC.md), which also lists what is out of scope.

Keep each pull request to one change.

## Set up

See "Build" in the [README](README.md).

## Checks

CI runs these on Windows; run them before opening a pull request:

```sh
bun run test
bun run build
cargo fmt --all --check
cargo clippy --locked -p zas -p zas-core --all-targets -- -D warnings
cargo test --locked -p zas -p zas-core
```

From WSL, put `scripts/windows.sh` in place of `cargo` for the last two.

## Rules

- `crates/zas-core` holds the logic and must not depend on Tauri or Windows.
  `domain` depends on nothing else in the project. Write the test first.
- No text for the user in the code: add a key to `locales/`.
- The UI sends the id of a result back, never a command or a path.
- Never build a shell command from what the user types.
- No telemetry. No network requests from the app except the two opt-in ones (the update check and the currency rates), both through `curl.exe`.
- Add a dependency only when it earns its maintenance cost, and say why.
- If you could not check a Windows behaviour on Windows, say so and open the pull
  request as a draft.

## License

Contributions are accepted under [GPL-3.0](LICENSE).
