import type { Result } from "./api";

/** The id of the wiki page about what a result is; the app builds the address. */
export function helpTopicOf(result: Result | undefined): string {
  if (!result) return "home";
  const { id } = result;
  switch (result.kind) {
    case "project":
      return "projects";
    case "port":
      return "ports";
    case "file":
      return "files";
    case "window":
      return "windows";
    case "clip":
      return "clipboard";
    case "snippet":
      return "snippets";
    case "emoji":
      return "emoji";
    case "script":
    case "scriptError":
      return "scripts";
    case "help":
      return id.startsWith("help:") ? id.slice("help:".length) : "home";
    case "calculation":
      return id === "convert" ? "converter" : "applications";
    case "keyword":
      if (id.startsWith("web:")) return "web";
      if (id.startsWith("builtin:capture")) return "screenshot";
      if (id === "builtin:snippets") return "snippets";
      if (id === "builtin:commands") return "scripts";
      if (id === "builtin:settings") return "themes";
      if (id.startsWith("system:")) return "system";
      return "applications";
    case "application":
      return "applications";
  }
}
