import { expect, test } from "bun:test";
import { blockSize, contrastOf, isVisible, type Shape } from "./draw";

const shape = (over: Partial<Shape>): Shape => ({
  tool: "rect",
  color: "#e5322d",
  width: 3,
  points: [{ x: 10, y: 10 }],
  ...over,
});

test("a click without a drag draws nothing, except a step", () => {
  expect(isVisible(shape({}))).toBe(false);
  expect(isVisible(shape({ points: [{ x: 10, y: 10 }, { x: 40, y: 30 }] }))).toBe(true);
  expect(isVisible(shape({ tool: "step" }))).toBe(true);
});

test("a text needs something written", () => {
  expect(isVisible(shape({ tool: "text", text: "  " }))).toBe(false);
  expect(isVisible(shape({ tool: "text" }))).toBe(false);
  expect(isVisible(shape({ tool: "text", text: "hi" }))).toBe(true);
});

test("a blur hides detail with squares that are never tiny", () => {
  expect(blockSize(1)).toBe(6);
  expect(blockSize(6)).toBe(24);
});

test("text and step numbers read over any colour", () => {
  expect(contrastOf("#ffffff")).toBe("#000000");
  expect(contrastOf("#f5c211")).toBe("#000000");
  expect(contrastOf("#1b1b1f")).toBe("#ffffff");
  expect(contrastOf("#3584e4")).toBe("#ffffff");
});
