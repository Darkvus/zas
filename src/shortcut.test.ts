import { describe, expect, it } from "bun:test";
import { shortcutFromEvent } from "./shortcut";

const keys = (code: string, held: Partial<Record<"ctrlKey" | "altKey" | "shiftKey" | "metaKey", boolean>> = {}) =>
  shortcutFromEvent({ code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...held });

describe("shortcutFromEvent", () => {
  it("names letters, digits and modifiers in a fixed order", () => {
    expect(keys("KeyS", { shiftKey: true, ctrlKey: true })).toBe("Ctrl+Shift+S");
    expect(keys("Digit4", { altKey: true })).toBe("Alt+4");
    expect(keys("Space", { altKey: true, shiftKey: true })).toBe("Alt+Shift+Space");
  });

  it("recognises Win+Space", () => {
    expect(keys("Space", { metaKey: true })).toBe("Win+Space");
    expect(keys("KeyS", { metaKey: true })).toBe("Super+S");
  });

  it("waits while only modifiers are held", () => {
    expect(keys("ControlLeft", { ctrlKey: true })).toBeNull();
    expect(keys("ShiftRight", { shiftKey: true })).toBeNull();
  });

  it("refuses a bare letter, but takes F keys and PrintScreen alone", () => {
    expect(keys("KeyA")).toBeNull();
    expect(keys("F9")).toBe("F9");
    expect(keys("PrintScreen")).toBe("PrintScreen");
  });

  it("ignores keys it has no name for", () => {
    expect(keys("IntlBackslash", { ctrlKey: true })).toBeNull();
  });
});
