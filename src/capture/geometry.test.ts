import { expect, test } from "bun:test";
import {
  arrowHead,
  clampPoint,
  fitsIn,
  rectAt,
  contains,
  handleAt,
  moveRect,
  rectFrom,
  resizeRect,
  toolbarPosition,
} from "./geometry";

const bounds = { w: 1000, h: 600 };

test("a rectangle is the same whichever way it is dragged", () => {
  const expected = { x: 10, y: 20, w: 30, h: 40 };
  expect(rectFrom({ x: 10, y: 20 }, { x: 40, y: 60 })).toEqual(expected);
  expect(rectFrom({ x: 40, y: 60 }, { x: 10, y: 20 })).toEqual(expected);
  expect(rectFrom({ x: 40, y: 20 }, { x: 10, y: 60 })).toEqual(expected);
});

test("points stay on the screen", () => {
  expect(clampPoint({ x: -5, y: 700 }, bounds)).toEqual({ x: 0, y: 600 });
});

test("a selection moves but never leaves the screen", () => {
  const rect = { x: 100, y: 100, w: 200, h: 100 };
  expect(moveRect(rect, 50, -20, bounds)).toEqual({ x: 150, y: 80, w: 200, h: 100 });
  expect(moveRect(rect, -500, -500, bounds)).toEqual({ x: 0, y: 0, w: 200, h: 100 });
  expect(moveRect(rect, 5000, 5000, bounds)).toEqual({ x: 800, y: 500, w: 200, h: 100 });
});

test("a point on the edge is inside", () => {
  const rect = { x: 10, y: 10, w: 10, h: 10 };
  expect(contains(rect, { x: 20, y: 20 })).toBe(true);
  expect(contains(rect, { x: 21, y: 15 })).toBe(false);
});

test("finds the handle under the pointer, preferring the nearest", () => {
  const rect = { x: 100, y: 100, w: 200, h: 100 };
  expect(handleAt(rect, { x: 102, y: 98 }, 8)).toBe("nw");
  expect(handleAt(rect, { x: 200, y: 101 }, 8)).toBe("n");
  expect(handleAt(rect, { x: 299, y: 150 }, 8)).toBe("e");
  expect(handleAt(rect, { x: 200, y: 150 }, 8)).toBeNull();
  // A tiny selection: the corner under the pointer wins, not the side.
  const tiny = { x: 100, y: 100, w: 10, h: 10 };
  expect(handleAt(tiny, { x: 110, y: 110 }, 8)).toBe("se");
});

test("resizing moves only the edges of the handle", () => {
  const rect = { x: 100, y: 100, w: 200, h: 100 };
  expect(resizeRect(rect, "e", { x: 400, y: 999 }, bounds)).toEqual({ x: 100, y: 100, w: 300, h: 100 });
  expect(resizeRect(rect, "nw", { x: 50, y: 60 }, bounds)).toEqual({ x: 50, y: 60, w: 250, h: 140 });
  expect(resizeRect(rect, "s", { x: 0, y: 5000 }, bounds)).toEqual({ x: 100, y: 100, w: 200, h: 500 });
});

test("dragging a side past the other flips the selection", () => {
  const rect = { x: 100, y: 100, w: 200, h: 100 };
  expect(resizeRect(rect, "e", { x: 40, y: 150 }, bounds)).toEqual({ x: 40, y: 100, w: 60, h: 100 });
});

test("the tool bar sits below the selection, aligned to its right edge", () => {
  const bar = { w: 300, h: 40 };
  const selection = { x: 100, y: 100, w: 400, h: 200 };
  expect(toolbarPosition(selection, bounds, bar, 8)).toEqual({ x: 200, y: 308 });
});

test("the tool bar goes above when there is no room below", () => {
  const bar = { w: 300, h: 40 };
  const selection = { x: 100, y: 300, w: 400, h: 290 };
  expect(toolbarPosition(selection, bounds, bar, 8)).toEqual({ x: 200, y: 252 });
});

test("the tool bar goes inside a selection that fills the screen", () => {
  const bar = { w: 300, h: 40 };
  const position = toolbarPosition({ x: 0, y: 0, w: 1000, h: 600 }, bounds, bar, 8);
  expect(position).toEqual({ x: 700, y: 552 });
});

test("the tool bar never leaves the screen sideways", () => {
  const bar = { w: 300, h: 40 };
  expect(toolbarPosition({ x: 0, y: 0, w: 100, h: 100 }, bounds, bar, 8).x).toBe(0);
  expect(toolbarPosition({ x: 950, y: 0, w: 50, h: 100 }, bounds, bar, 8).x).toBe(700);
});

test("the head of an arrow is behind its tip and symmetric", () => {
  const [a, b] = arrowHead({ x: 0, y: 0 }, { x: 100, y: 0 }, 20);
  expect(a.x).toBeCloseTo(b.x);
  expect(a.x).toBeLessThan(100);
  expect(a.y).toBeCloseTo(-b.y);
  expect(Math.hypot(100 - a.x, a.y)).toBeCloseTo(20);
});

test("the window in view is the first one that holds the point", () => {
  const top = { x: 100, y: 100, w: 200, h: 200 };
  const below = { x: 0, y: 0, w: 500, h: 500 };
  expect(rectAt([top, below], { x: 150, y: 150 })).toBe(top);
  expect(rectAt([top, below], { x: 400, y: 400 })).toBe(below);
  expect(rectAt([top, below], { x: 900, y: 900 })).toBeNull();
});

test("a remembered area is only used where it fits", () => {
  expect(fitsIn({ x: 10, y: 10, w: 100, h: 50 }, bounds)).toBe(true);
  expect(fitsIn({ x: 950, y: 10, w: 100, h: 50 }, bounds)).toBe(false);
  expect(fitsIn({ x: 10, y: 10, w: 0, h: 50 }, bounds)).toBe(false);
});
