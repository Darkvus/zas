import type { Result } from "./api";
import type { Key } from "./i18n";

/** What a key press does with the selected result, as the footer shows it. */
export interface FooterAction {
  label: Key;
  /** The keys of one chord, one chip each. */
  keys: string[];
}

const ENTER = "↵";

/**
 * The actions of a result, the primary one (plain Enter) first. The modifiers
 * of a project are the ones `choiceOf` maps to the other ways of opening it.
 */
export function footerActions(result: Result | undefined): FooterAction[] {
  switch (result?.kind) {
    case undefined:
    case "scriptError":
      return [];
    case "project":
      return [
        { label: "footer.projectCode", keys: [ENTER] },
        { label: "footer.projectTerminal", keys: ["Ctrl", ENTER] },
        { label: "footer.projectClaude", keys: ["Shift", ENTER] },
        { label: "footer.projectWindows", keys: ["Alt", ENTER] },
      ];
    case "keyword":
      return [{ label: "footer.complete", keys: ["Tab"] }];
    case "snippet":
      return [
        { label: "footer.copy", keys: [ENTER] },
        { label: "footer.paste", keys: ["Ctrl", ENTER] },
      ];
    case "calculation":
    case "clip":
      return [{ label: "footer.copy", keys: [ENTER] }];
    case "window":
      return [{ label: "footer.switch", keys: [ENTER] }];
    case "port":
      return [{ label: "footer.stop", keys: [ENTER] }];
    case "script":
      return [{ label: "footer.run", keys: [ENTER] }];
    case "application":
    case "file":
      return [{ label: "footer.open", keys: [ENTER] }];
  }
}

/** Which way of opening a project the modifiers of an Enter press choose. */
export function choiceOf(
  result: Result | undefined,
  modifiers: { ctrl: boolean; shift: boolean; alt: boolean },
): number {
  if (result?.kind === "snippet") return modifiers.ctrl ? 1 : 0;
  if (result?.kind !== "project") return 0;
  return modifiers.ctrl ? 1 : modifiers.shift ? 2 : modifiers.alt ? 3 : 0;
}
