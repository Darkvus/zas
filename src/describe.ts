import type { Result } from "./api";
import { type Locale, t } from "./i18n";

/** The two lines of a result, in the language in use. */
export function describe(result: Result, locale: Locale): { title: string; subtitle: string } {
  return {
    // A failed command explains itself; anything else shows its own title.
    title: result.reason ? t(locale, result.reason.key, result.reason.params) : result.title,
    // A hint is translated by the app; a script may name its own result; otherwise
    // the line says what kind of result it is.
    subtitle: result.hint
      ? t(locale, result.hint.key, result.hint.params)
      : (result.subtitle ?? t(locale, `result.${result.kind}`)),
  };
}

/** What the tile beside a result shows: its own badge, or the first letter. */
export function badgeOf(result: Result, title: string): string {
  if (result.badge) return result.badge;
  if (result.kind === "scriptError") return "!";
  const first = Array.from(title).find((character) => /[\p{L}\p{N}]/u.test(character));
  return first ? first.toLocaleUpperCase() : "·";
}
