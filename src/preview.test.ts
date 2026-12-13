import { expect, test } from "bun:test";
import type { Result } from "./api";
import { formatModified, NARROW_WIDTH, previewable, WIDE_WIDTH, windowWidth } from "./preview";

const base: Result = {
  id: "x",
  title: "x",
  subtitle: null,
  reason: null,
  hint: null,
  badge: null,
  icon: null,
  kind: "application",
};

test("projects, files and clipboard entries have a preview", () => {
  expect(previewable({ ...base, kind: "project" })).toBe(true);
  expect(previewable({ ...base, kind: "file" })).toBe(true);
  expect(previewable({ ...base, kind: "clip" })).toBe(true);
  expect(previewable({ ...base, kind: "snippet" })).toBe(true);
  expect(previewable(base)).toBe(false);
  expect(previewable({ ...base, kind: "calculation" })).toBe(false);
  expect(previewable(undefined)).toBe(false);
});

test("the window is wide while any result can be previewed", () => {
  const list = [base, { ...base, id: "y", kind: "project" as const }];
  expect(windowWidth(true, list)).toBe(WIDE_WIDTH);
  expect(windowWidth(true, [base])).toBe(NARROW_WIDTH);
  expect(windowWidth(true, [])).toBe(NARROW_WIDTH);
});

test("a preview that is turned off never widens the window", () => {
  expect(windowWidth(false, [{ ...base, kind: "file" }])).toBe(NARROW_WIDTH);
});

test("a modification date is written for the language", () => {
  const text = formatModified(1_700_000_000, "en");
  expect(text).toContain("2023");
  expect(formatModified(1_700_000_000, "es")).not.toBe("");
});
