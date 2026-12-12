import { expect, test } from "bun:test";
import { themeStyle } from "./theme";

test("the theme sets its attributes and the accent", () => {
  const style = themeStyle({ theme: "dark", accent: "#ff8800", onAccent: "#0f1226", backdrop: "mica" });
  expect(style.attributes).toEqual({ "data-theme": "dark", "data-backdrop": "mica" });
  expect(style.variables).toEqual({ "--accent": "#ff8800", "--on-accent": "#0f1226" });
});

test("without an accent the theme's own colour stays", () => {
  const style = themeStyle({ theme: "system", accent: null, onAccent: "#ffffff", backdrop: "solid" });
  expect(style.variables).toEqual({ "--accent": null, "--on-accent": null });
});
