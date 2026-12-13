import { expect, test } from "bun:test";
import type { Result } from "./api";
import { helpTopicOf } from "./help";

const base: Result = {
  id: "x",
  title: "x",
  subtitle: null,
  reason: null,
  hint: null,
  badge: null,
  icon: null,
  kind: "application",
};
const topic = (kind: Result["kind"], id = "x") => helpTopicOf({ ...base, kind, id });

test("nothing selected opens the start page", () => {
  expect(helpTopicOf(undefined)).toBe("home");
});

test("each kind of result opens the page about it", () => {
  expect(topic("project")).toBe("projects");
  expect(topic("port")).toBe("ports");
  expect(topic("file")).toBe("files");
  expect(topic("window")).toBe("windows");
  expect(topic("clip")).toBe("clipboard");
  expect(topic("snippet")).toBe("snippets");
  expect(topic("emoji")).toBe("emoji");
  expect(topic("script")).toBe("scripts");
  expect(topic("application")).toBe("applications");
  expect(topic("calculation", "calc")).toBe("applications");
  expect(topic("calculation", "convert")).toBe("converter");
});

test("commands open the page of what they do", () => {
  expect(topic("keyword", "web:g:rust")).toBe("web");
  expect(topic("keyword", "builtin:captureAll")).toBe("screenshot");
  expect(topic("keyword", "builtin:settings")).toBe("themes");
  expect(topic("keyword", "system:lock")).toBe("system");
  expect(topic("keyword", "something")).toBe("applications");
});

test("a help result opens its own page", () => {
  expect(topic("help", "help:ports")).toBe("ports");
  expect(topic("help", "help:home")).toBe("home");
});
