import type { Result } from "./api";
import type { Locale } from "./i18n";

/** The window is this wide while a preview can be shown, and `NARROW_WIDTH` otherwise. */
export const NARROW_WIDTH = 680;
export const WIDE_WIDTH = 900;

/** What the preview pane shows, as `preview` returns it. */
export type PreviewData =
  | {
      kind: "project";
      place: string;
      path: string;
      branch: string | null;
      dirty: boolean;
      commits: string[];
      readme: string | null;
    }
  | {
      kind: "file";
      path: string;
      size: string | null;
      /** Seconds since 1970. */
      modified: number | null;
      content: "text" | "binary" | "folder" | "unreadable";
      text: string | null;
      truncated: boolean;
    }
  | { kind: "clip"; text: string; chars: number };

/** How long the selection must rest before the preview is asked for. */
export const PREVIEW_DELAY_MS = 120;

/** Whether the pane has anything to show for a result of this kind. */
export function previewable(result: Result | undefined): boolean {
  return result?.kind === "project" || result?.kind === "file" || result?.kind === "clip" || result?.kind === "snippet";
}

/**
 * The width of the window. It depends on whether any result can be previewed, not on
 * the selected one, so that moving through a mixed list does not resize the window.
 */
export function windowWidth(enabled: boolean, results: Result[]): number {
  return enabled && results.some(previewable) ? WIDE_WIDTH : NARROW_WIDTH;
}

/** A date from the file system, in the language in use. */
export function formatModified(seconds: number, locale: Locale): string {
  return new Date(seconds * 1000).toLocaleString(locale, {
    dateStyle: "medium",
    timeStyle: "short",
  });
}
