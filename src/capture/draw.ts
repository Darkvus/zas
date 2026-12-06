import { arrowHead, type Point } from "./geometry";

export type Tool = "pen" | "line" | "arrow" | "rect" | "mark" | "blur" | "step" | "text";

export interface Shape {
  tool: Tool;
  color: string;
  /** In picture pixels. */
  width: number;
  /** The path for the pen; the two corners or ends for the others; the spot for a step or a text. */
  points: Point[];
  /** What a text says. */
  text?: string;
  /** The number a step shows. */
  step?: number;
}

/** Tools that act at a single point instead of along a drag. */
export const POINT_TOOLS: readonly Tool[] = ["step", "text"];

/** Whether a shape is worth keeping: a click without a drag draws nothing. */
export function isVisible(shape: Shape): boolean {
  const [first, ...rest] = shape.points;
  if (!first) return false;
  if (shape.tool === "text") return (shape.text ?? "").trim().length > 0;
  if (shape.tool === "step") return true;
  return rest.some((point) => Math.hypot(point.x - first.x, point.y - first.y) >= 2);
}

/** The side of the squares that hide what a blur covers, in picture pixels. */
export function blockSize(width: number): number {
  return Math.max(6, Math.round(width * 4));
}

/** Black or white, whichever reads better over `color` (`#rrggbb`). */
export function contrastOf(color: string): string {
  const value = Number.parseInt(color.slice(1), 16);
  const [r, g, b] = [(value >> 16) & 255, (value >> 8) & 255, value & 255];
  return 0.299 * r + 0.587 * g + 0.114 * b > 150 ? "#000000" : "#ffffff";
}

function rectOf(first: Point, last: Point) {
  return {
    x: Math.min(first.x, last.x),
    y: Math.min(first.y, last.y),
    w: Math.abs(last.x - first.x),
    h: Math.abs(last.y - first.y),
  };
}

/** Draws a shape. A blur needs the picture it hides. */
export function drawShape(
  ctx: CanvasRenderingContext2D,
  shape: Shape,
  picture?: CanvasImageSource,
): void {
  const [first, ...rest] = shape.points;
  const last = rest.at(-1) ?? first;
  if (!first || !last) return;
  ctx.save();
  ctx.strokeStyle = shape.color;
  ctx.fillStyle = shape.color;
  ctx.lineWidth = shape.width;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  switch (shape.tool) {
    case "pen":
      ctx.beginPath();
      ctx.moveTo(first.x, first.y);
      for (const point of rest) ctx.lineTo(point.x, point.y);
      ctx.stroke();
      break;
    case "line":
      ctx.beginPath();
      ctx.moveTo(first.x, first.y);
      ctx.lineTo(last.x, last.y);
      ctx.stroke();
      break;
    case "arrow": {
      ctx.beginPath();
      ctx.moveTo(first.x, first.y);
      ctx.lineTo(last.x, last.y);
      for (const wing of arrowHead(first, last, shape.width * 5)) {
        ctx.moveTo(last.x, last.y);
        ctx.lineTo(wing.x, wing.y);
      }
      ctx.stroke();
      break;
    }
    case "rect": {
      const r = rectOf(first, last);
      ctx.beginPath();
      ctx.rect(r.x, r.y, r.w, r.h);
      ctx.stroke();
      break;
    }
    case "mark": {
      const r = rectOf(first, last);
      ctx.globalAlpha = 0.4;
      ctx.fillRect(r.x, r.y, r.w, r.h);
      break;
    }
    case "blur": {
      const r = rectOf(first, last);
      if (!picture || r.w < 1 || r.h < 1) break;
      const block = blockSize(shape.width);
      const small = document.createElement("canvas");
      small.width = Math.max(1, Math.ceil(r.w / block));
      small.height = Math.max(1, Math.ceil(r.h / block));
      const small2d = small.getContext("2d");
      if (!small2d) break;
      small2d.imageSmoothingEnabled = true;
      small2d.drawImage(picture, r.x, r.y, r.w, r.h, 0, 0, small.width, small.height);
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(small, 0, 0, small.width, small.height, r.x, r.y, small.width * block, small.height * block);
      break;
    }
    case "step": {
      const radius = shape.width * 4;
      ctx.beginPath();
      ctx.arc(first.x, first.y, radius, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = contrastOf(shape.color);
      ctx.font = `bold ${radius * 1.2}px system-ui, sans-serif`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(String(shape.step ?? 1), first.x, first.y + radius * 0.06);
      break;
    }
    case "text": {
      const size = shape.width * 6;
      ctx.font = `bold ${size}px system-ui, sans-serif`;
      ctx.textBaseline = "top";
      ctx.lineWidth = Math.max(2, size / 6);
      ctx.strokeStyle = contrastOf(shape.color);
      shape.text?.split("\n").forEach((line, index) => {
        const y = first.y + index * size * 1.25;
        ctx.strokeText(line, first.x, y);
        ctx.fillText(line, first.x, y);
      });
      break;
    }
  }
  ctx.restore();
}
