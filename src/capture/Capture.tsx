import { listen } from "@tauri-apps/api/event";
import {
  type PointerEvent,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { api } from "../api";
import { type Key, type Locale, type Message, t, toMessage } from "../i18n";
import { wslPath } from "./paths";
import { shapeAt, translate } from "./move";
import { drawShape, isVisible, POINT_TOOLS, type Shape, type Tool } from "./draw";
import {
  type Handle,
  type Point,
  type Rect,
  type Size,
  clampPoint,
  contains,
  fitsIn,
  handleAt,
  handlePoints,
  moveRect,
  rectAt,
  rectFrom,
  resizeRect,
  toolbarPosition,
} from "./geometry";
import {
  ArrowIcon,
  BlurIcon,
  CloseIcon,
  CopyIcon,
  LineIcon,
  MarkIcon,
  PenIcon,
  RectIcon,
  SaveIcon,
  StepIcon,
  TextIcon,
  UndoIcon,
  WeightIcon,
} from "./icons";

const COLORS = ["#e5322d", "#f5c211", "#2ec27e", "#3584e4", "#1b1b1f", "#ffffff"];
const TOOLS: { tool: Tool; icon: () => React.JSX.Element; label: Key }[] = [
  { tool: "pen", icon: PenIcon, label: "capture.pen" },
  { tool: "line", icon: LineIcon, label: "capture.line" },
  { tool: "arrow", icon: ArrowIcon, label: "capture.arrow" },
  { tool: "rect", icon: RectIcon, label: "capture.rect" },
  { tool: "mark", icon: MarkIcon, label: "capture.mark" },
  { tool: "blur", icon: BlurIcon, label: "capture.blur" },
  { tool: "step", icon: StepIcon, label: "capture.step" },
  { tool: "text", icon: TextIcon, label: "capture.text" },
];
/** Stroke widths in screen pixels: thin, medium, thick. Text and steps grow with them. */
const WEIGHTS = [2, 3, 5];
/** Sizes in screen pixels as the user sees them. */
const HANDLE = 5;
const REACH = 10;
const MIN_SELECTION = 4;
const SAVED_NOTICE_MS = 1800;

type Drag =
  | { kind: "select"; origin: Point }
  | { kind: "move"; start: Rect; from: Point }
  | { kind: "resize"; start: Rect; handle: Handle }
  | { kind: "draw" }
  | { kind: "shape"; index: number; from: Point; before: Shape[]; moved: boolean };

const CURSORS: Record<Handle, string> = {
  nw: "nwse-resize",
  se: "nwse-resize",
  ne: "nesw-resize",
  sw: "nesw-resize",
  n: "ns-resize",
  s: "ns-resize",
  e: "ew-resize",
  w: "ew-resize",
};

/** How wide a line of a text is when drawn at `size`. */
const textWidth = (line: string, size: number): number => {
  const ctx = document.createElement("canvas").getContext("2d");
  if (!ctx) return line.length * size * 0.6;
  ctx.font = `bold ${size}px system-ui, sans-serif`;
  return ctx.measureText(line).width;
};

const nextPaint = () =>
  new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())));

export function Capture() {
  const canvas = useRef<HTMLCanvasElement>(null);
  const bar = useRef<HTMLDivElement>(null);
  const source = useRef<HTMLCanvasElement | null>(null);
  const drag = useRef<Drag | null>(null);
  /** The last area copied or saved, for `R`. */
  const lastArea = useRef<Rect | null>(null);

  const [size, setSize] = useState<Size | null>(null);
  const [selection, setSelection] = useState<Rect | null>(null);
  const [shapes, setShapes] = useState<Shape[]>([]);
  const [draft, setDraft] = useState<Shape | null>(null);
  /** The annotations as they were before each change, for undo. */
  const [past, setPast] = useState<Shape[][]>([]);
  const [tool, setTool] = useState<Tool | null>(null);
  const [color, setColor] = useState(COLORS[0] ?? "#e5322d");
  const [weight, setWeight] = useState(1);
  /** Windows in the picture, and the one under the pointer. */
  const [windows, setWindows] = useState<Rect[]>([]);
  const [hover, setHover] = useState<Rect | null>(null);
  /** A text being typed: where it goes, in picture pixels. */
  const [typing, setTyping] = useState<{ at: Point; value: string } | null>(null);
  const [locale, setLocale] = useState<Locale>("en");
  const [notice, setNotice] = useState<string | null>(null);
  /** The bar waits while the selection is being dragged. */
  const [dragging, setDragging] = useState(false);
  const [barSize, setBarSize] = useState<Size>({ w: 380, h: 44 });

  const say = useCallback(
    (message: Message, current: Locale) => setNotice(t(current, message.key, message.params)),
    [],
  );

  const close = useCallback(() => {
    source.current = null;
    setSize(null);
    setSelection(null);
    setShapes([]);
    setPast([]);
    setDraft(null);
    setTool(null);
    setTyping(null);
    setHover(null);
    setNotice(null);
    api.captureClose().catch((reason) => console.error(reason));
  }, []);

  // A new picture arrives every time a screenshot starts.
  const load = useCallback(async () => {
    const buffer = await api.takeScreenshot().catch(() => null);
    if (!buffer) return;
    const status = await api.status().catch(() => null);
    if (status) setLocale(status.locale);
    const view = new DataView(buffer);
    const [width, height] = [view.getUint32(0, true), view.getUint32(4, true)];
    const picture = document.createElement("canvas");
    picture.width = width;
    picture.height = height;
    const pixels = new Uint8ClampedArray(buffer, 8, width * height * 4);
    picture.getContext("2d")?.putImageData(new ImageData(pixels, width, height), 0, 0);
    source.current = picture;
    setHover(null);
    setWindows(
      await api
        .captureWindows()
        .then((list) => list.map(([x, y, w, h]) => ({ x, y, w, h })))
        .catch(() => []),
    );
    setSelection(null);
    setShapes([]);
    setPast([]);
    setDraft(null);
    setTool(null);
    setNotice(null);
    setSize({ w: width, h: height });
    // Only a picture that is already on screen may be shown, or it would flash.
    await nextPaint();
    await api.captureShow();
  }, []);

  useEffect(() => {
    void load();
    const stop = listen("capture-ready", () => void load());
    return () => {
      stop.then((unlisten) => unlisten(), (reason) => console.error(reason));
    };
  }, [load]);

  useLayoutEffect(() => {
    const element = bar.current;
    if (element && (element.offsetWidth !== barSize.w || element.offsetHeight !== barSize.h)) {
      setBarSize({ w: element.offsetWidth, h: element.offsetHeight });
    }
  });

  // Picture pixels for every screen pixel, which is more than one on a sharp screen.
  const scale = size ? size.w / window.innerWidth : 1;

  useEffect(() => {
    const element = canvas.current;
    if (element && size) {
      element.width = size.w;
      element.height = size.h;
    }
  }, [size]);

  useEffect(() => {
    const element = canvas.current;
    const picture = source.current;
    const ctx = element?.getContext("2d");
    if (!element || !picture || !size || !ctx) return;
    ctx.drawImage(picture, 0, 0);
    ctx.fillStyle = "rgba(0, 0, 0, 0.5)";
    if (!selection) {
      ctx.beginPath();
      ctx.rect(0, 0, size.w, size.h);
      if (hover) ctx.rect(hover.x, hover.y, hover.w, hover.h);
      ctx.fill("evenodd");
      if (hover) {
        ctx.strokeStyle = "#8b7cff";
        ctx.lineWidth = 3 * scale;
        ctx.strokeRect(hover.x, hover.y, hover.w, hover.h);
      }
      return;
    }
    ctx.beginPath();
    ctx.rect(0, 0, size.w, size.h);
    ctx.rect(selection.x, selection.y, selection.w, selection.h);
    ctx.fill("evenodd");

    ctx.save();
    ctx.beginPath();
    ctx.rect(selection.x, selection.y, selection.w, selection.h);
    ctx.clip();
    for (const shape of draft ? [...shapes, draft] : shapes) drawShape(ctx, shape, picture);
    ctx.restore();

    ctx.strokeStyle = "#ffffff";
    ctx.lineWidth = scale;
    ctx.strokeRect(selection.x, selection.y, selection.w, selection.h);
    ctx.fillStyle = "#ffffff";
    ctx.strokeStyle = "#5b4cdb";
    const half = HANDLE * scale;
    for (const { point } of handlePoints(selection)) {
      ctx.fillRect(point.x - half, point.y - half, half * 2, half * 2);
      ctx.strokeRect(point.x - half, point.y - half, half * 2, half * 2);
    }
  }, [size, selection, shapes, draft, scale, hover]);

  /** The selection with its annotations, as pixels. */
  const render = (): HTMLCanvasElement | null => {
    const picture = source.current;
    if (!selection || !picture) return null;
    lastArea.current = selection;
    const [x, y] = [Math.round(selection.x), Math.round(selection.y)];
    const [w, h] = [Math.max(1, Math.round(selection.w)), Math.max(1, Math.round(selection.h))];
    const out = document.createElement("canvas");
    out.width = w;
    out.height = h;
    const ctx = out.getContext("2d");
    if (!ctx) return null;
    ctx.drawImage(picture, x, y, w, h, 0, 0, w, h);
    ctx.translate(-x, -y);
    for (const shape of shapes) drawShape(ctx, shape, picture);
    return out;
  };

  const fail = (reason: unknown) => say(toMessage(reason), locale);

  const copy = async () => {
    const out = render();
    const ctx = out?.getContext("2d");
    if (!out || !ctx) return;
    try {
      const { data } = ctx.getImageData(0, 0, out.width, out.height);
      await api.copyImage(out.width, out.height, new Uint8Array(data.buffer, data.byteOffset, data.length));
      close();
    } catch (reason) {
      fail(reason);
    }
  };

  /** Saves the picture; then, optionally, puts its path on the clipboard or shows it. */
  const save = async (after: "none" | "path" | "wsl" | "folder" = "none") => {
    const out = render();
    if (!out) return;
    try {
      const png = await new Promise<Blob | null>((done) => out.toBlob(done, "image/png"));
      if (!png) throw new Error("no PNG");
      const path = await api.saveImage(await png.arrayBuffer());
      let key: Key = "capture.saved";
      let shown = path;
      if (after === "path") {
        await api.copyText(path);
        key = "capture.savedPath";
      } else if (after === "wsl") {
        const linux = wslPath(path);
        if (linux) {
          await api.copyText(linux);
          shown = linux;
          key = "capture.savedWsl";
        }
      } else if (after === "folder") {
        await api.revealImage(path);
      }
      setNotice(t(locale, key, { path: shown }));
      setTimeout(close, SAVED_NOTICE_MS);
    } catch (reason) {
      fail(reason);
    }
  };

  const undo = () => {
    const previous = past.at(-1);
    if (!previous) return;
    setShapes(previous);
    setPast(past.slice(0, -1));
  };

  const add = (shape: Shape) => {
    setPast((list) => [...list, shapes]);
    setShapes([...shapes, shape]);
  };

  /** The annotation under `point` that a drag would move, or -1. */
  const held = (point: Point): number =>
    selection && contains(selection, point)
      ? shapeAt(shapes, point, (REACH / 2) * scale, tool === null, textWidth)
      : -1;

  const commitText = () => {
    if (typing && selection) {
      const text = typing.value;
      const shape: Shape = {
        tool: "text",
        color,
        width: (WEIGHTS[weight] ?? 3) * scale,
        points: [typing.at],
        text,
      };
      if (isVisible(shape)) add(shape);
    }
    setTyping(null);
  };

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // A text being typed keeps its keys, apart from Escape which abandons it.
      if (typing) return;
      const control = event.ctrlKey || event.metaKey;
      const key = event.key.toLowerCase();
      if (event.key === "Escape") close();
      else if (event.key === "Enter" || (control && key === "c")) void copy();
      else if (control && key === "s") void save(event.shiftKey ? "folder" : "none");
      else if (control && key === "p") void save("path");
      else if (control && key === "l") void save("wsl");
      else if (control && key === "z") undo();
      else if (key === "r" && !control && !selection && size && lastArea.current && fitsIn(lastArea.current, size))
        setSelection(lastArea.current);
      else return;
      event.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const toImage = (event: PointerEvent): Point => {
    const box = event.currentTarget.getBoundingClientRect();
    return size
      ? clampPoint(
          {
            x: ((event.clientX - box.left) * size.w) / box.width,
            y: ((event.clientY - box.top) * size.h) / box.height,
          },
          size,
        )
      : { x: 0, y: 0 };
  };

  const inside = (rect: Rect, point: Point): Point => ({
    x: Math.min(Math.max(point.x, rect.x), rect.x + rect.w),
    y: Math.min(Math.max(point.y, rect.y), rect.y + rect.h),
  });

  const onDown = (event: PointerEvent<HTMLCanvasElement>) => {
    if (!size || event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    setDragging(true);
    const point = toImage(event);
    const handle = selection ? handleAt(selection, point, REACH * scale) : null;
    if (selection && handle) {
      drag.current = { kind: "resize", start: selection, handle };
    } else if (held(point) >= 0) {
      drag.current = { kind: "shape", index: held(point), from: point, before: shapes, moved: false };
    } else if (selection && contains(selection, point)) {
      if (tool) {
        drag.current = { kind: "draw" };
        const steps = shapes.filter((shape) => shape.tool === "step").length;
        setDraft({
          tool,
          color,
          width: (WEIGHTS[weight] ?? 3) * scale,
          points: [point],
          step: steps + 1,
        });
      } else {
        drag.current = { kind: "move", start: selection, from: point };
      }
    } else {
      drag.current = { kind: "select", origin: point };
      setSelection(null);
      setShapes([]);
      setPast([]);
      setTool(null);
    }
  };

  const onMove = (event: PointerEvent<HTMLCanvasElement>) => {
    if (!size) return;
    const point = toImage(event);
    const current = drag.current;
    if (!current) {
      if (!selection) setHover(rectAt(windows, point));
      const handle = selection ? handleAt(selection, point, REACH * scale) : null;
      event.currentTarget.style.cursor = handle
        ? CURSORS[handle]
        : held(point) >= 0
          ? "move"
          : selection && contains(selection, point)
          ? tool
            ? "crosshair"
            : "move"
          : "crosshair";
      return;
    }
    switch (current.kind) {
      case "select":
        setSelection(rectFrom(current.origin, point));
        break;
      case "resize":
        setSelection(resizeRect(current.start, current.handle, point, size));
        break;
      case "move":
        setSelection(moveRect(current.start, point.x - current.from.x, point.y - current.from.y, size));
        break;
      case "shape":
        if (selection) {
          // The pointer stays in the area, so what it holds cannot be lost outside it.
          const to = inside(selection, point);
          const [dx, dy] = [to.x - current.from.x, to.y - current.from.y];
          current.moved ||= dx !== 0 || dy !== 0;
          setShapes(
            current.before.map((shape, index) =>
              index === current.index ? translate(shape, dx, dy) : shape,
            ),
          );
        }
        break;
      case "draw":
        if (selection) {
          const next = inside(selection, point);
          setDraft((shape) =>
            shape && {
              ...shape,
              points: POINT_TOOLS.includes(shape.tool)
                ? shape.points
                : shape.tool === "pen"
                  ? [...shape.points, next]
                  : [shape.points[0] ?? next, next],
            },
          );
        }
        break;
    }
  };

  const onUp = () => {
    const current = drag.current;
    drag.current = null;
    setDragging(false);
    const tiny = !selection || selection.w < MIN_SELECTION * scale || selection.h < MIN_SELECTION * scale;
    if (current?.kind === "select" && tiny) {
      // A click, not a drag: take the window that was under it.
      setSelection(hover);
    }
    if (current?.kind === "shape" && current.moved) setPast((list) => [...list, current.before]);
    if (current?.kind === "draw" && draft) {
      if (draft.tool === "text") {
        // The words come from a box where the click was.
        setTyping({ at: draft.points[0] ?? { x: 0, y: 0 }, value: "" });
      } else if (isVisible(draft)) {
        add(draft);
      }
      setDraft(null);
    }
  };

  const chosen = selection && selection.w >= 1 && selection.h >= 1 ? selection : null;
  const css = (rect: Rect): Rect => ({
    x: rect.x / scale,
    y: rect.y / scale,
    w: rect.w / scale,
    h: rect.h / scale,
  });
  const area = chosen ? css(chosen) : null;
  const place =
    area &&
    toolbarPosition(area, { w: window.innerWidth, h: window.innerHeight }, barSize, 8);

  return (
    <main className="capture">
      <canvas
        ref={canvas}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerCancel={onUp}
      />
      {!chosen && <p className="capture-hint">{t(locale, "capture.hint")}</p>}
      {area && chosen && (
        <p
          className="capture-size"
          style={{ left: area.x, top: area.y > 26 ? area.y - 24 : area.y + 4 }}
        >
          {Math.round(chosen.w)} × {Math.round(chosen.h)}
        </p>
      )}
      {place && !dragging && (
        <div ref={bar} className="capture-bar" style={{ left: place.x, top: place.y }} role="toolbar">
          {TOOLS.map(({ tool: name, icon: ToolIcon, label }) => (
            <button
              key={name}
              type="button"
              title={t(locale, label)}
              aria-label={t(locale, label)}
              aria-pressed={tool === name}
              onClick={() => setTool(tool === name ? null : name)}
            >
              <ToolIcon />
            </button>
          ))}
          <button
            type="button"
            className="weight"
            title={t(locale, "capture.weight")}
            aria-label={t(locale, "capture.weight")}
            onClick={() => setWeight((current) => (current + 1) % WEIGHTS.length)}
          >
            <WeightIcon />
            <span className="weight-dots">{"•".repeat(weight + 1)}</span>
          </button>
          <span className="swatches" role="group" aria-label={t(locale, "capture.color")}>
            {COLORS.map((swatch) => (
              <button
                key={swatch}
                type="button"
                className="swatch"
                style={{ background: swatch }}
                title={t(locale, "capture.color")}
                aria-label={`${t(locale, "capture.color")} ${swatch}`}
                aria-pressed={color === swatch}
                onClick={() => setColor(swatch)}
              />
            ))}
          </span>
          <button type="button" title={t(locale, "capture.undo")} aria-label={t(locale, "capture.undo")} disabled={past.length === 0} onClick={undo}>
            <UndoIcon />
          </button>
          <button type="button" title={t(locale, "capture.save")} aria-label={t(locale, "capture.save")} onClick={() => void save()}>
            <SaveIcon />
          </button>
          <button type="button" className="primary" title={t(locale, "capture.copy")} aria-label={t(locale, "capture.copy")} onClick={() => void copy()}>
            <CopyIcon />
          </button>
          <button type="button" title={t(locale, "capture.close")} aria-label={t(locale, "capture.close")} onClick={close}>
            <CloseIcon />
          </button>
        </div>
      )}
      {typing && area && (
        <textarea
          className="capture-text"
          autoFocus
          rows={1}
          value={typing.value}
          style={{
            left: typing.at.x / scale,
            top: typing.at.y / scale,
            color,
            fontSize: ((WEIGHTS[weight] ?? 3) * 6),
          }}
          aria-label={t(locale, "capture.text")}
          onChange={(event) => setTyping({ ...typing, value: event.target.value })}
          onBlur={commitText}
          onKeyDown={(event) => {
            event.stopPropagation();
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault();
              commitText();
            } else if (event.key === "Escape") {
              event.preventDefault();
              setTyping(null);
            }
          }}
        />
      )}
      {notice && (
        <p className="capture-notice" role="alert">
          {notice}
        </p>
      )}
    </main>
  );
}
