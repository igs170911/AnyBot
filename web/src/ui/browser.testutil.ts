import { fireEvent, screen } from "@testing-library/react";
import { vi } from "vitest";

/** jsdom has no matchMedia or ResizeObserver; the filter bar and the pickers need both. */
export function stubBrowser(phone = false) {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: phone && /max-width/.test(query),
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
}

/** Open the Select named `label` and pick the option whose text is `option`. */
export function pickOption(label: string, option: string) {
  fireEvent.click(screen.getByRole("button", { name: label }));
  fireEvent.click(screen.getByRole("option", { name: option }));
}
