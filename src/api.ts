import { invoke } from "@tauri-apps/api/core";
import type { Locale, Message } from "./i18n";
import type { PreviewData } from "./preview";
import type { Theme } from "./theme";

export interface Result {
  id: string;
  title: string;
  subtitle: string | null;
  reason: Message | null;
  hint: Message | null;
  badge: string | null;
  /** The application whose icon the tile shows. */
  icon: string | null;
  kind: "application" | "keyword" | "script" | "scriptError" | "project" | "port" | "file" | "window" | "clip" | "snippet" | "emoji" | "help" | "calculation";
}

/** What the window does after a result was run. */
export interface Ran {
  complete: string | null;
  notice: Message | null;
}

export interface Status {
  hotkey: string;
  problem: Message | null;
  locale: Locale;
  theme: Theme;
  /** Whether the preview pane is on. */
  preview: boolean;
}

/** What the settings window shows. */
export interface Settings {
  hotkey: string;
  captureHotkey: string;
  language: "system" | Locale;
  autostart: boolean;
  checkUpdates: boolean;
  currencyRates: boolean;
  theme: Theme;
  /** The accent as written in the file, even when it cannot be read. */
  accentText: string | null;
  /** The id of the editor chosen, or `auto`. */
  editor: string;
  editors: { id: string; name: string }[];
  problem: Message | null;
}

export const api = {
  search: (query: string) => invoke<Result[]>("search", { query }),
  /** `choice` 0 is the result's own action; 1 and up are its alternatives. */
  run: (id: string, choice = 0) => invoke<Ran>("run", { id, choice }),
  hide: () => invoke<void>("hide"),
  /** Null when the result has nothing to preview. */
  preview: (id: string) => invoke<PreviewData | null>("preview", { id }),
  setPreview: (enabled: boolean) => invoke<Status>("set_preview", { enabled }),
  cancelRun: () => invoke<void>("cancel_run"),
  status: () => invoke<Status>("status"),
  setHotkey: (shortcut: string) => invoke<Status>("set_hotkey", { shortcut }),
  appIcon: (id: string) => invoke<ArrayBuffer>("app_icon", { id }),
  settings: () => invoke<Settings>("settings"),
  setCaptureHotkey: (shortcut: string) => invoke<Settings>("set_capture_hotkey", { shortcut }),
  setLanguage: (language: string) => invoke<Settings>("set_language", { language }),
  setAutostart: (enabled: boolean) => invoke<Settings>("set_autostart", { enabled }),
  setCheckUpdates: (enabled: boolean) => invoke<Settings>("set_check_updates", { enabled }),
  openHelp: (topic: string) => invoke<void>("open_help", { topic }),
  setCurrencyRates: (enabled: boolean) => invoke<Settings>("set_currency_rates", { enabled }),
  openCommandsFolder: () => invoke<void>("open_commands_folder"),
  editCommands: () => invoke<void>("edit_commands"),
  setEditor: (editor: string) => invoke<Settings>("set_editor", { editor }),
  setTheme: (theme: string) => invoke<Settings>("set_theme", { theme }),
  /** An empty text takes the accent away. */
  setAccent: (accent: string) => invoke<Settings>("set_accent", { accent }),
  setBackdrop: (backdrop: string) => invoke<Settings>("set_backdrop", { backdrop }),
  openSettingsFile: () => invoke<void>("open_settings_file"),
  // The screenshot: a picture is too large for JSON, so it travels as raw bytes.
  takeScreenshot: () => invoke<ArrayBuffer>("take_screenshot"),
  captureShow: () => invoke<void>("capture_show"),
  captureClose: () => invoke<void>("capture_close"),
  /** Windows in the picture as `[x, y, width, height]`, the one on top first. */
  captureWindows: () => invoke<[number, number, number, number][]>("capture_windows"),
  copyImage: (width: number, height: number, pixels: Uint8Array) =>
    invoke<void>("copy_image", pixels, {
      headers: { width: String(width), height: String(height) },
    }),
  saveImage: (png: ArrayBuffer) => invoke<string>("save_image", png),
  copyText: (text: string) => invoke<void>("copy_text", { text }),
  revealImage: (path: string) => invoke<void>("reveal_image", { path }),
  openKeyboardSettings: () => invoke<void>("open_keyboard_settings"),
};
