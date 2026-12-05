import { arrowHead, type Point } from "./geometry";

export type Tool = "pen" | "line" | "arrow" | "rect";

export interface Shape {
  tool: Tool;
  color: string;
  /** In picture pixels. */
  width: number;
  /** The path for the pen; the two corners or ends for the others. */
  points: Point[];
}

/** Whether a shape is worth keeping: a click without a drag draws nothing. */
export function isVisible(shape: Shape): boolean {
  const [first, ...rest] = shape.points;
  if (!first) return false;
  return rest.some((point) => Math.hypot(point.x - first.x, point.y - first.y) >= 2);
}

export function drawShape(ctx: CanvasRenderingContext2D, shape: Shape): void {
  const [first, ...rest] = shape.points;
  const last = rest.at(-1);
  if (!first || !last) return;
  ctx.save();
  ctx.strokeStyle = shape.color;
  ctx.lineWidth = shape.width;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.beginPath();
  switch (shape.tool) {
    case "pen":
      ctx.moveTo(first.x, first.y);
      for (const point of rest) ctx.lineTo(point.x, point.y);
      break;
    case "line":
      ctx.moveTo(first.x, first.y);
      ctx.lineTo(last.x, last.y);
      break;
    case "arrow": {
      ctx.moveTo(first.x, first.y);
      ctx.lineTo(last.x, last.y);
      for (const wing of arrowHead(first, last, shape.width * 5)) {
        ctx.moveTo(last.x, last.y);
        ctx.lineTo(wing.x, wing.y);
      }
      break;
    }
    case "rect":
      ctx.rect(
        Math.min(first.x, last.x),
        Math.min(first.y, last.y),
        Math.abs(last.x - first.x),
        Math.abs(last.y - first.y),
      );
      break;
  }
  ctx.stroke();
  ctx.restore();
}
