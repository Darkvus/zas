export interface Point {
  x: number;
  y: number;
}

export interface Size {
  w: number;
  h: number;
}

export interface Rect extends Point, Size {}

export type Handle = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w";

const clamp = (value: number, low: number, high: number) => Math.min(Math.max(value, low), high);

export function clampPoint(point: Point, bounds: Size): Point {
  return { x: clamp(point.x, 0, bounds.w), y: clamp(point.y, 0, bounds.h) };
}

/** The rectangle between two corners, whichever way it was dragged. */
export function rectFrom(a: Point, b: Point): Rect {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    w: Math.abs(a.x - b.x),
    h: Math.abs(a.y - b.y),
  };
}

export function contains(rect: Rect, point: Point): boolean {
  return (
    point.x >= rect.x &&
    point.x <= rect.x + rect.w &&
    point.y >= rect.y &&
    point.y <= rect.y + rect.h
  );
}

/** Moves a rectangle without letting it leave the bounds. */
export function moveRect(rect: Rect, dx: number, dy: number, bounds: Size): Rect {
  return {
    ...rect,
    x: clamp(rect.x + dx, 0, bounds.w - rect.w),
    y: clamp(rect.y + dy, 0, bounds.h - rect.h),
  };
}

const HANDLES: Handle[] = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];

function handlePoint(rect: Rect, handle: Handle): Point {
  const x = handle.includes("w") ? rect.x : handle.includes("e") ? rect.x + rect.w : rect.x + rect.w / 2;
  const y = handle.includes("n") ? rect.y : handle.includes("s") ? rect.y + rect.h : rect.y + rect.h / 2;
  return { x, y };
}

export function handlePoints(rect: Rect): { handle: Handle; point: Point }[] {
  return HANDLES.map((handle) => ({ handle, point: handlePoint(rect, handle) }));
}

/** The handle under the point, if any. Corners win over the middle of a side. */
export function handleAt(rect: Rect, point: Point, reach: number): Handle | null {
  let best: { handle: Handle; distance: number } | null = null;
  for (const { handle, point: at } of handlePoints(rect)) {
    const distance = Math.max(Math.abs(at.x - point.x), Math.abs(at.y - point.y));
    if (distance <= reach && (!best || distance < best.distance)) best = { handle, distance };
  }
  return best?.handle ?? null;
}

/**
 * Drags a handle of `start` to `to`. Dragging past the opposite side flips the
 * rectangle instead of making it negative.
 */
export function resizeRect(start: Rect, handle: Handle, to: Point, bounds: Size): Rect {
  const target = clampPoint(to, bounds);
  let [left, top, right, bottom] = [start.x, start.y, start.x + start.w, start.y + start.h];
  if (handle.includes("w")) left = target.x;
  if (handle.includes("e")) right = target.x;
  if (handle.includes("n")) top = target.y;
  if (handle.includes("s")) bottom = target.y;
  return rectFrom({ x: left, y: top }, { x: right, y: bottom });
}

/**
 * Where the tool bar goes: below the selection and aligned with its right edge,
 * above it when there is no room below, inside it as a last resort.
 */
export function toolbarPosition(selection: Rect, bounds: Size, bar: Size, gap: number): Point {
  const x = clamp(selection.x + selection.w - bar.w, 0, Math.max(0, bounds.w - bar.w));
  const below = selection.y + selection.h + gap;
  if (below + bar.h <= bounds.h) return { x, y: below };
  const above = selection.y - gap - bar.h;
  if (above >= 0) return { x, y: above };
  return { x, y: clamp(selection.y + selection.h - bar.h - gap, 0, Math.max(0, bounds.h - bar.h)) };
}

/** The two ends of the head of an arrow that points from `from` to `to`. */
export function arrowHead(from: Point, to: Point, length: number): [Point, Point] {
  const angle = Math.atan2(to.y - from.y, to.x - from.x);
  const spread = Math.PI / 7;
  const wing = (turn: number): Point => ({
    x: to.x - length * Math.cos(angle + turn),
    y: to.y - length * Math.sin(angle + turn),
  });
  return [wing(spread), wing(-spread)];
}

/** The first rectangle that holds the point: with windows listed from the top, the one in view. */
export function rectAt(rects: Rect[], point: Point): Rect | null {
  return rects.find((r) => contains(r, point)) ?? null;
}

/** Whether a rectangle seen on a picture of another size still lies inside this one. */
export function fitsIn(rect: Rect, size: Size): boolean {
  return rect.w >= 1 && rect.h >= 1 && rect.x >= 0 && rect.y >= 0 && rect.x + rect.w <= size.w && rect.y + rect.h <= size.h;
}
