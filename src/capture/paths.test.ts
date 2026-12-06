import { expect, test } from "bun:test";
import { wslPath } from "./paths";

test("a Windows path becomes the one WSL mounts it at", () => {
  expect(wslPath("C:\\Users\\Ana\\Pictures\\Zas\\Zas 2026.png")).toBe(
    "/mnt/c/Users/Ana/Pictures/Zas/Zas 2026.png",
  );
  expect(wslPath("D:/x/y.png")).toBe("/mnt/d/x/y.png");
});

test("what is not on a drive has no WSL path", () => {
  expect(wslPath("\\\\server\\share\\x.png")).toBeNull();
  expect(wslPath("relative.png")).toBeNull();
});
