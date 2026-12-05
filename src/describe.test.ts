import { expect, test } from "bun:test";
import type { Result } from "./api";
import { badgeOf, describe } from "./describe";

const base: Result = {
  id: "x",
  title: "Paint",
  subtitle: null,
  reason: null,
  hint: null,
  badge: null,
    icon: null,
  kind: "application",
};

test("an application is named by its kind", () => {
  expect(describe(base, "en")).toEqual({ title: "Paint", subtitle: "Application" });
  expect(describe(base, "es").subtitle).toBe("Aplicación");
});

test("a script result uses its own subtitle, or says it is a command", () => {
  const item: Result = { ...base, kind: "script", title: "Open it", subtitle: "my-repo" };
  expect(describe(item, "en")).toEqual({ title: "Open it", subtitle: "my-repo" });
  expect(describe({ ...item, subtitle: null }, "es").subtitle).toBe("Comando");
});

test("a failed command is explained in the language in use", () => {
  const failed: Result = {
    ...base,
    kind: "scriptError",
    title: "Latest PR",
    reason: { key: "script.timedOut", params: { name: "Latest PR", seconds: "2" } },
  };
  expect(describe(failed, "en")).toEqual({
    title: "Latest PR did not answer within 2 s.",
    subtitle: "Script error",
  });
  expect(describe(failed, "es").title).toBe("Latest PR no ha respondido en 2 s.");
});

test("a hint is translated, and wins over a subtitle", () => {
  const keyword: Result = {
    ...base,
    kind: "keyword",
    title: "Deploy",
    subtitle: "ignored",
    hint: { key: "keyword.use", params: { keyword: "dp" } },
  };
  expect(describe(keyword, "en").subtitle).toBe("Type dp, a space and your query");
  expect(describe(keyword, "es").subtitle).toBe("Escribe dp, un espacio y tu consulta");
});

test("the tile shows the badge, a mark for errors, or the first letter", () => {
  expect(badgeOf({ ...base, badge: "pr" }, "Pull requests")).toBe("pr");
  expect(badgeOf({ ...base, kind: "scriptError" }, "Whatever")).toBe("!");
  expect(badgeOf(base, "paint")).toBe("P");
  expect(badgeOf(base, "  ¡Ñandú!")).toBe("Ñ");
  expect(badgeOf(base, "***")).toBe("·");
});
