import { fireEvent, screen, within } from "@testing-library/react";

// jsdom has no ResizeObserver, which usePlacement (Select, RowActions menus) needs.
if (!("ResizeObserver" in globalThis)) {
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
}

/** Open the Select named `label` (inside `scope`, default the page) and pick the option named `option`. */
export function pick(
  label: string,
  option: string | RegExp,
  scope: HTMLElement = document.body,
) {
  fireEvent.click(
    within(scope).getByRole("button", { name: label, expanded: false }),
  );
  fireEvent.click(screen.getByRole("option", { name: option }));
}
