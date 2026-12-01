export type ThemeChoice = "light" | "dark" | "system";

export function isThemeChoice(v: unknown): v is ThemeChoice {
  return v === "light" || v === "dark" || v === "system";
}

/** What `data-theme` should be for a choice, given the OS preference. */
export function resolveTheme(
  choice: ThemeChoice,
  systemDark: boolean,
): "light" | "dark" {
  if (choice === "system") return systemDark ? "dark" : "light";
  return choice;
}

const query = "(prefers-color-scheme: dark)";

let current: ThemeChoice = "system";

function paint() {
  const dark = window.matchMedia(query).matches;
  document.documentElement.dataset.theme = resolveTheme(current, dark);
}

let listening = false;

/** Apply a choice to the page at once. "system" follows the OS live. */
export function applyTheme(choice: ThemeChoice) {
  current = choice;
  if (!listening) {
    listening = true;
    window.matchMedia(query).addEventListener("change", paint);
  }
  paint();
}
