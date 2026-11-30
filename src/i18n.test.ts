import { describe, expect, test } from "bun:test";
import { type Message, t, toMessage } from "./i18n";

describe("t", () => {
  test("returns the text of the chosen language", () => {
    expect(t("en", "search.empty")).toBe("No results");
    expect(t("es", "search.empty")).toBe("Sin resultados");
  });

  test("fills placeholders once", () => {
    const params = { path: "{{reason}}", reason: "denied" };
    expect(t("en", "error.settingsRead", params)).toBe("Cannot read {{reason}}: denied");
  });

  test("leaves a placeholder without a value visible", () => {
    expect(t("en", "error.runFailed")).toBe("Could not open it: {{reason}}");
  });
});

describe("toMessage", () => {
  test("keeps messages sent by the app", () => {
    const message: Message = { key: "error.unknownResult", params: {} };
    expect(toMessage(message)).toEqual(message);
  });

  test("wraps anything else, including unknown keys", () => {
    expect(toMessage("boom")).toEqual({ key: "error.unexpected", params: { reason: "boom" } });
    expect(toMessage({ key: "nope", params: {} }).key).toBe("error.unexpected");
  });
});
