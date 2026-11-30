import en from "../locales/en.json";
import es from "../locales/es.json";

export type Locale = "en" | "es";
export type Key = keyof typeof en;

export interface Message {
  key: Key;
  params: Record<string, string>;
}

// The type makes a key missing from a catalog a compile error.
const catalogs: Record<Locale, Record<Key, string>> = { en, es };

export function t(locale: Locale, key: Key, params: Record<string, string> = {}): string {
  return catalogs[locale][key].replace(
    /\{\{(\w+)\}\}/g,
    (placeholder, name: string) => params[name] ?? placeholder,
  );
}

function isMessage(value: unknown): value is Message {
  if (typeof value !== "object" || value === null) return false;
  const { key, params } = value as Partial<Message>;
  return typeof key === "string" && Object.hasOwn(en, key) && typeof params === "object";
}

/** Turns a failure of any shape into something that can be translated. */
export function toMessage(reason: unknown): Message {
  return isMessage(reason)
    ? reason
    : { key: "error.unexpected", params: { reason: String(reason) } };
}
