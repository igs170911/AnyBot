/** The key that goes with a letter for a shortcut here: ⌘ on a Mac, else Ctrl. */
export const MOD =
  typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform)
    ? "⌘"
    : "Ctrl";
