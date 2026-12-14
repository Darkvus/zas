import { blockSize, type Shape } from "./draw";
import { contains, type Point, type Rect } from "./geometry";

/** The same shape, `dx` and `dy` picture pixels further on. */
export function translate(shape: Shape, dx: number, dy: number): Shape {
  return { ...shape, points: shape.points.map((point) => ({ x: point.x + dx, y: point.y + dy })) };
}

function distance(point: Point, a: Point, b: Point): number {
  const [dx, dy] = [b.x - a.x, b.y - a.y];
  const length = dx * dx + dy * dy;
  const along = length
    ? Math.min(1, Math.max(0, ((point.x - a.x) * dx + (point.y - a.y) * dy) / length))
    : 0;
  return Math.hypot(point.x - a.x - along * dx, point.y - a.y - along * dy);
}

function nearPath(point: Point, path: Point[], reach: number): boolean {
  return path.some((a, index) => distance(point, a, path[index + 1] ?? a) <= reach);
}

function grow(rect: Rect, by: number): Rect {
  return { x: rect.x - by, y: rect.y - by, w: rect.w + by * 2, h: rect.h + by * 2 };
}

/**
 * Whether `point` takes hold of a shape. An outlined rectangle is held by its border.
 * A highlight or a blur is held anywhere inside when `filled`, and by its border
 * otherwise, so that a tool can draw over it.
 */
function hits(
  shape: Shape,
  point: Point,
  reach: number,
  filled: boolean,
  textWidth: (line: string, size: number) => number,
): boolean {
  const [first] = shape.points;
  const last = shape.points.at(-1);
  if (!first || !last) return false;
  const near = reach + shape.width / 2;
  switch (shape.tool) {
    case "pen":
    case "line":
    case "arrow":
      return nearPath(point, shape.points, near);
    case "step":
      return Math.hypot(point.x - first.x, point.y - first.y) <= shape.width * 4 + reach;
    case "text": {
      const size = shape.width * 6;
      const lines = (shape.text ?? "").split("\n");
      const w = Math.max(...lines.map((line) => textWidth(line, size)));
      return contains(grow({ x: first.x, y: first.y, w, h: lines.length * size * 1.25 }, reach), point);
    }
    default: {
      const x = Math.min(first.x, last.x);
      const y = Math.min(first.y, last.y);
      let [w, h] = [Math.abs(last.x - first.x), Math.abs(last.y - first.y)];
      if (shape.tool === "blur") {
        // The squares are whole, so they reach past the corner that was dragged to.
        const block = blockSize(shape.width);
        [w, h] = [Math.ceil(w / block) * block, Math.ceil(h / block) * block];
      }
      if (filled && shape.tool !== "rect") return contains(grow({ x, y, w, h }, reach), point);
      const corners = [
        { x, y },
        { x: x + w, y },
        { x: x + w, y: y + h },
        { x, y: y + h },
        { x, y },
      ];
      return nearPath(point, corners, near);
    }
  }
}

/** The index of the top shape that `point` takes hold of, or -1. */
export function shapeAt(
  shapes: Shape[],
  point: Point,
  reach: number,
  filled: boolean,
  textWidth: (line: string, size: number) => number,
): number {
  for (let index = shapes.length - 1; index >= 0; index -= 1) {
    const shape = shapes[index];
    if (shape && hits(shape, point, reach, filled, textWidth)) return index;
  }
  return -1;
}
