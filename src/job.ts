import { type Message } from "./i18n";

export interface Chunk {
  stream: "out" | "err";
  text: string;
}

/** A command that shows its output in the launcher. */
export interface Job {
  id: number;
  name: string;
  chunks: Chunk[];
  /** Set once it has ended. */
  end: { ok: boolean; message: Message } | null;
}

/** More than this is no use on screen; the oldest text goes first. */
export const MAX_CHARS = 200_000;

/** Adds what a command printed. Neighbouring pieces of one stream are joined. */
export function appendChunk(chunks: Chunk[], added: Chunk): Chunk[] {
  const last = chunks.at(-1);
  const next =
    last && last.stream === added.stream
      ? [...chunks.slice(0, -1), { stream: last.stream, text: last.text + added.text }]
      : [...chunks, added];
  return trim(next);
}

function trim(chunks: Chunk[]): Chunk[] {
  let excess = chunks.reduce((total, chunk) => total + chunk.text.length, 0) - MAX_CHARS;
  const kept: Chunk[] = [];
  for (const chunk of chunks) {
    if (excess <= 0) {
      kept.push(chunk);
    } else if (chunk.text.length > excess) {
      kept.push({ stream: chunk.stream, text: chunk.text.slice(excess) });
      excess = 0;
    } else {
      excess -= chunk.text.length;
    }
  }
  return kept;
}
