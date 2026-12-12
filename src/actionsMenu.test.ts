import { expect, test } from "bun:test";
import { canOpenMenu, menuEntries, menuKey } from "./actionsMenu";
import type { FooterAction } from "./footer";

const actions: FooterAction[] = [
  { label: "footer.projectCode", keys: ["↵"] },
  { label: "footer.projectTerminal", keys: ["Ctrl", "↵"] },
  { label: "footer.projectClaude", keys: ["Shift", "↵"] },
];
const text = (action: FooterAction) => action.label.replace("footer.project", "");

test("no filter lists every action with its choice", () => {
  expect(menuEntries(actions, text, "").map((entry) => entry.choice)).toEqual([0, 1, 2]);
});

test("the filter keeps the original choice, ignoring case and accents", () => {
  const found = menuEntries(actions, (a) => (a === actions[1] ? "Térmínal" : "x"), " TERM ");
  expect(found.map((entry) => entry.choice)).toEqual([1]);
  expect(menuEntries(actions, text, "zzz")).toEqual([]);
});

test("Esc and Ctrl+K close, arrows wrap, Enter runs the highlighted one", () => {
  const plain = { ctrlKey: false };
  expect(menuKey({ key: "Escape", ...plain }, 0, 3)).toEqual({ kind: "close" });
  expect(menuKey({ key: "k", ctrlKey: true }, 0, 3)).toEqual({ kind: "close" });
  expect(menuKey({ key: "ArrowUp", ...plain }, 0, 3)).toEqual({ kind: "move", index: 2 });
  expect(menuKey({ key: "ArrowDown", ...plain }, 2, 3)).toEqual({ kind: "move", index: 0 });
  expect(menuKey({ key: "Enter", ...plain }, 1, 3)).toEqual({ kind: "run", position: 1 });
});

test("Enter does nothing with no match or while composing", () => {
  expect(menuKey({ key: "Enter", ctrlKey: false }, 0, 0)).toEqual({ kind: "none" });
  expect(menuKey({ key: "Enter", ctrlKey: false, isComposing: true }, 0, 3)).toEqual({ kind: "none" });
  expect(menuKey({ key: "a", ctrlKey: false }, 0, 3)).toEqual({ kind: "none" });
});

test("the menu opens only with more than one action", () => {
  expect(canOpenMenu(actions)).toBe(true);
  expect(canOpenMenu(actions.slice(0, 1))).toBe(false);
  expect(canOpenMenu([])).toBe(false);
});
