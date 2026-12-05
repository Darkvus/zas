import { expect, test } from "bun:test";
import type { Result } from "./api";
import { flatten, groupResults } from "./groups";

const result = (id: string, kind: Result["kind"]): Result => ({
  id,
  title: id,
  subtitle: null,
  reason: null,
  hint: null,
  badge: null,
  icon: null,
  kind,
});

test("results are grouped by kind, in the order the kinds first appear", () => {
  const groups = groupResults([
    result("a1", "application"),
    result("k1", "keyword"),
    result("a2", "application"),
    result("k2", "keyword"),
  ]);
  expect(groups.map((group) => group.kind)).toEqual(["application", "keyword"]);
  expect(groups[0]?.results.map((r) => r.id)).toEqual(["a1", "a2"]);
  expect(groups[1]?.results.map((r) => r.id)).toEqual(["k1", "k2"]);
});

test("the order for the arrow keys is the order on screen", () => {
  const groups = groupResults([result("a1", "application"), result("k1", "keyword"), result("a2", "application")]);
  expect(flatten(groups).map((r) => r.id)).toEqual(["a1", "a2", "k1"]);
});

test("no results, no groups", () => {
  expect(groupResults([])).toEqual([]);
});
