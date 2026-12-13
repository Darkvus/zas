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
      // A web search is opened, not completed; Ctrl+Enter copies its address.
      return isWebSearch(result)
        ? [
            { label: "footer.open", keys: [ENTER] },
            { label: "footer.copyUrl", keys: ["Ctrl", ENTER] },
          ]
        : [{ label: "footer.complete", keys: ["Tab"] }];
    case "snippet":
    case "emoji":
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
    case "file":
      return [
        { label: "footer.open", keys: [ENTER] },
        { label: "footer.copyPath", keys: ["Ctrl", ENTER] },
      ];
    case "application":
    case "help":
      return [{ label: "footer.open", keys: [ENTER] }];
  }
}

/** A result of `g rust` and the like: its alternative copies the address. */
export function isWebSearch(result: Result | undefined): boolean {
  return result?.kind === "keyword" && result.id.startsWith("web:");
}

/** Whether Tab completes the result, as for a command. */
export function completes(result: Result | undefined): result is Result {
  return result?.kind === "keyword" && !isWebSearch(result);
}

/** Which way of opening a project the modifiers of an Enter press choose. */
export function choiceOf(
  result: Result | undefined,
  modifiers: { ctrl: boolean; shift: boolean; alt: boolean },
): number {
  // These have one alternative, chosen with Ctrl: paste the text, copy the path or the address.
  if (result?.kind === "snippet" ||
    result?.kind === "emoji" || result?.kind === "file" || isWebSearch(result)) {
    return modifiers.ctrl ? 1 : 0;
  }
  if (result?.kind !== "project") return 0;
  return modifiers.ctrl ? 1 : modifiers.shift ? 2 : modifiers.alt ? 3 : 0;
}
