# Translating Zas

Each language is one file in `locales/`. English (`en.json`) is the reference.

## Improve a translation

Edit the value, never the key. Keep placeholders such as `{{path}}` exactly as
they are: Zas fills them in.

## Add a language

1. Copy `locales/en.json` to `locales/<code>.json` and translate the values.
2. Add the language to `Locale` in `crates/zas-core/src/domain/locale.rs`, with
   its tag and its test.
3. Load the catalog in `crates/zas-core/src/application/translations.rs` and in
   `src/i18n.ts`.
4. List it under its own name in `src-tauri/src/interface/tray.rs`.

`cargo test` fails if a catalog lacks a key, has a blank value or changes a
placeholder, and `bun run build` fails if the UI uses a key that does not exist.
