import type { FooterAction } from "./footer";
import { moveSelection } from "./selection";

/** An action of the menu, with the choice the UI sends back to run it. */
export interface MenuEntry {
  action: FooterAction;
  /** The position of the action among all of them, which is the choice of `api.run`. */
  choice: number;
  text: string;
}

/** The actions whose text contains what was typed, ignoring case and accents, in their order. */
export function menuEntries(
  actions: FooterAction[],
  textOf: (action: FooterAction) => string,
  filter: string,
): MenuEntry[] {
  const plain = (text: string) =>
    text
      .normalize("NFD")
      .replace(/\p{M}/gu, "")
      .toLowerCase();
  const wanted = plain(filter.trim());
  return actions
    .map((action, choice) => ({ action, choice, text: textOf(action) }))
    .filter((entry) => plain(entry.text).includes(wanted));
}

/** What the menu does with a key press. */
export type MenuOutcome =
  | { kind: "none" }
  | { kind: "close" }
  | { kind: "move"; index: number }
  | { kind: "run"; position: number };

export function menuKey(
  event: { key: string; ctrlKey: boolean; isComposing?: boolean },
  index: number,
  count: number,
): MenuOutcome {
  if (event.key === "Escape" || (event.ctrlKey && event.key.toLowerCase() === "k")) {
    return { kind: "close" };
  }
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    return { kind: "move", index: moveSelection(index, event.key === "ArrowDown" ? 1 : -1, count) };
  }
  if (event.key === "Enter" && !event.isComposing && count > 0) {
    return { kind: "run", position: Math.min(index, count - 1) };
  }
  return { kind: "none" };
}

/** Whether Ctrl+K has anything to open: a result with more than one action. */
export function canOpenMenu(actions: FooterAction[]): boolean {
  return actions.length > 1;
}
