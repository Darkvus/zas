import { expect, test } from "bun:test";
import type { Result } from "./api";
import { choiceOf, completes, footerActions } from "./footer";

const base: Result = {
  id: "x",
  title: "Paint",
  subtitle: null,
  reason: null,
  hint: null,
  badge: null,
  icon: null,
  kind: "application",
};

test("nothing selected, or a script error, has no actions", () => {
  expect(footerActions(undefined)).toEqual([]);
  expect(footerActions({ ...base, kind: "scriptError" })).toEqual([]);
});

test("every other kind starts with its primary action", () => {
  expect(footerActions({ ...base, kind: "help" })[0]?.label).toBe("footer.open");
  expect(footerActions(base)[0]).toEqual({ label: "footer.open", keys: ["↵"] });
  expect(footerActions({ ...base, kind: "port" })[0]?.label).toBe("footer.stop");
  expect(footerActions({ ...base, kind: "keyword" })[0]?.label).toBe("footer.complete");
});

test("a project lists the four ways of opening it, in the order of the choices", () => {
  const actions = footerActions({ ...base, kind: "project" });
  expect(actions.map((action) => action.keys)).toEqual([
    ["↵"],
    ["Ctrl", "↵"],
    ["Shift", "↵"],
    ["Alt", "↵"],
  ]);
});

test("the modifiers of Enter choose how a project opens", () => {
  const none = { ctrl: false, shift: false, alt: false };
  const project: Result = { ...base, kind: "project" };
  expect(choiceOf(project, none)).toBe(0);
  expect(choiceOf(project, { ...none, ctrl: true })).toBe(1);
  expect(choiceOf(project, { ...none, shift: true })).toBe(2);
  expect(choiceOf(project, { ...none, alt: true })).toBe(3);
  expect(choiceOf(base, { ...none, ctrl: true })).toBe(0);
});

test.each(["snippet", "emoji"] as const)("a %s is copied with Enter and pasted with Ctrl+Enter", (kind) => {
  const none = { ctrl: false, shift: false, alt: false };
  const snippet: Result = { ...base, kind };
  expect(footerActions(snippet)).toEqual([
    { label: "footer.copy", keys: ["↵"] },
    { label: "footer.paste", keys: ["Ctrl", "↵"] },
  ]);
  expect(choiceOf(snippet, none)).toBe(0);
  expect(choiceOf(snippet, { ...none, ctrl: true })).toBe(1);
  // Shift and Alt do nothing for it.
  expect(choiceOf(snippet, { ...none, shift: true })).toBe(0);
});

test("a file is opened with Enter and its path copied with Ctrl+Enter", () => {
  const none = { ctrl: false, shift: false, alt: false };
  const file: Result = { ...base, kind: "file", id: "file:C:\\a.txt" };
  expect(footerActions(file)).toEqual([
    { label: "footer.open", keys: ["↵"] },
    { label: "footer.copyPath", keys: ["Ctrl", "↵"] },
  ]);
  expect(choiceOf(file, none)).toBe(0);
  expect(choiceOf(file, { ...none, ctrl: true })).toBe(1);
  expect(choiceOf(file, { ...none, alt: true })).toBe(0);
});

test("a web search is opened with Enter and its address copied with Ctrl+Enter", () => {
  const none = { ctrl: false, shift: false, alt: false };
  const web: Result = { ...base, kind: "keyword", id: "web:g:rust" };
  expect(footerActions(web).map((action) => action.label)).toEqual(["footer.open", "footer.copyUrl"]);
  expect(choiceOf(web, { ...none, ctrl: true })).toBe(1);
  expect(completes(web)).toBe(false);
  // An ordinary command still completes and has no second action.
  const command: Result = { ...base, kind: "keyword", id: "builtin:settings" };
  expect(footerActions(command)).toEqual([{ label: "footer.complete", keys: ["Tab"] }]);
  expect(completes(command)).toBe(true);
  expect(choiceOf(command, { ...none, ctrl: true })).toBe(0);
});
