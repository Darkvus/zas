import { expect, test } from "bun:test";
import type { Shape } from "./draw";
import { shapeAt, translate } from "./move";

const shape = (over: Partial<Shape>): Shape => ({
  tool: "rect",
  color: "#e5322d",
  width: 2,
  points: [{ x: 10, y: 10 }, { x: 110, y: 60 }],
  ...over,
});

const at = (shapes: Shape[], x: number, y: number, filled = true) =>
  shapeAt(shapes, { x, y }, 4, filled, (line, size) => line.length * size * 0.5);

test("moving a shape moves all of its points", () => {
  expect(translate(shape({}), 5, -3).points).toEqual([{ x: 15, y: 7 }, { x: 115, y: 57 }]);
});

test("an outline is held by its border, not by what it frames", () => {
  expect(at([shape({})], 10, 30)).toBe(0);
  expect(at([shape({})], 60, 35)).toBe(-1);
});

test("a highlight or a blur is held inside, and by its border while a tool draws", () => {
  for (const tool of ["mark", "blur"] as const) {
    expect(at([shape({ tool })], 60, 35)).toBe(0);
    expect(at([shape({ tool })], 60, 35, false)).toBe(-1);
    expect(at([shape({ tool })], 10, 30, false)).toBe(0);
  }
});

test("lines, steps and texts are held where they are drawn", () => {
  expect(at([shape({ tool: "line" })], 60, 35)).toBe(0);
  expect(at([shape({ tool: "arrow" })], 60, 55)).toBe(-1);
  expect(at([shape({ tool: "step", points: [{ x: 50, y: 50 }] })], 56, 50)).toBe(0);
  expect(at([shape({ tool: "text", text: "hello", points: [{ x: 10, y: 10 }] })], 30, 16)).toBe(0);
  expect(at([shape({ tool: "text", text: "hello", points: [{ x: 10, y: 10 }] })], 90, 16)).toBe(-1);
});

test("the shape on top wins", () => {
  expect(at([shape({ tool: "mark" }), shape({ tool: "mark" })], 60, 35)).toBe(1);
  expect(at([], 60, 35)).toBe(-1);
});
