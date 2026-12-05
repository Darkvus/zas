import { expect, test } from "bun:test";
import { appendChunk, type Chunk, MAX_CHARS } from "./job";

test("pieces of the same stream are joined, a change of stream starts a new one", () => {
  let chunks: Chunk[] = [];
  chunks = appendChunk(chunks, { stream: "out", text: "a" });
  chunks = appendChunk(chunks, { stream: "out", text: "b\n" });
  chunks = appendChunk(chunks, { stream: "err", text: "oops\n" });
  chunks = appendChunk(chunks, { stream: "out", text: "c" });
  expect(chunks).toEqual([
    { stream: "out", text: "ab\n" },
    { stream: "err", text: "oops\n" },
    { stream: "out", text: "c" },
  ]);
});

test("adding does not change what was there", () => {
  const before: Chunk[] = [{ stream: "out", text: "x" }];
  appendChunk(before, { stream: "out", text: "y" });
  expect(before).toEqual([{ stream: "out", text: "x" }]);
});

test("the oldest text is dropped past the limit, and the newest is kept", () => {
  let chunks: Chunk[] = [{ stream: "out", text: "o".repeat(MAX_CHARS) }];
  chunks = appendChunk(chunks, { stream: "err", text: "new" });
  const total = chunks.reduce((sum, chunk) => sum + chunk.text.length, 0);
  expect(total).toBe(MAX_CHARS);
  expect(chunks.at(-1)).toEqual({ stream: "err", text: "new" });
  expect(chunks[0]?.text.length).toBe(MAX_CHARS - 3);
});

test("a chunk that is dropped whole leaves no empty piece", () => {
  const chunks = appendChunk(
    [
      { stream: "out", text: "a".repeat(10) },
      { stream: "err", text: "b".repeat(MAX_CHARS - 10) },
    ],
    { stream: "out", text: "c".repeat(20) },
  );
  expect(chunks.every((chunk) => chunk.text.length > 0)).toBe(true);
  expect(chunks.reduce((sum, chunk) => sum + chunk.text.length, 0)).toBe(MAX_CHARS);
});
