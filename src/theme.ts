/** How the windows look, as the backend reports it. */
export interface Theme {
  theme: "system" | "light" | "dark";
  /** `#rrggbb`, when the user chose a colour that can be read. */
  accent: string | null;
  /** The colour of text on the accent. */
  onAccent: string | null;
  backdrop: "solid" | "mica" | "acrylic";
}

/** The attributes and variables that give the page its colours. */
export function themeStyle(theme: Theme): {
  attributes: Record<string, string>;
  variables: Record<string, string | null>;
} {
  return {
    attributes: { "data-theme": theme.theme, "data-backdrop": theme.backdrop },
    variables: {
      "--accent": theme.accent,
      "--on-accent": theme.accent ? theme.onAccent : null,
    },
  };
}

/** Puts the theme on the page; a variable that is null goes back to the theme's own. */
export function applyTheme(theme: Theme, root: HTMLElement = document.documentElement) {
  const { attributes, variables } = themeStyle(theme);
  for (const [name, value] of Object.entries(attributes)) root.setAttribute(name, value);
  for (const [name, value] of Object.entries(variables)) {
    if (value) root.style.setProperty(name, value);
    else root.style.removeProperty(name);
  }
}
