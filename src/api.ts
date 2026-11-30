import { invoke } from "@tauri-apps/api/core";
import type { Locale, Message } from "./i18n";

export interface Result {
  id: string;
  title: string;
  kind: "application";
}

export interface Status {
  hotkey: string;
  problem: Message | null;
  locale: Locale;
}

export const api = {
  search: (query: string) => invoke<Result[]>("search", { query }),
  run: (id: string) => invoke<void>("run", { id }),
  hide: () => invoke<void>("hide"),
  status: () => invoke<Status>("status"),
  setHotkey: (shortcut: string) => invoke<Status>("set_hotkey", { shortcut }),
};
