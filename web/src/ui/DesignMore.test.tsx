import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { fakeApi } from "../lib/fakeApi.testutil";
import { DesignMore } from "./DesignMore";
import { DesignRich } from "./DesignRich";

beforeEach(() => {
  fakeApi({
    "GET /providers": { providers: [] },
    "GET /bots/:id/models": { main: null, fallbacks: [] },
    "GET /settings/:key": { value: "rules", source: "default" },
  });
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("#/design samples", () => {
  it("the_delete_check_opens_and_closes_and_the_toast_shows", async () => {
    render(<DesignMore />);
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.design.moreDeleteOpen") }),
    );
    const dialog = screen.getByRole("dialog");
    fireEvent.click(within(dialog).getAllByRole("button")[0] as HTMLElement);
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.design.moreToastShow") }),
    );
    expect(await screen.findByText(t("ui.toast.saved"))).toBeTruthy();
  });

  it("the_viewer_and_the_preview_open_and_close", () => {
    render(<DesignRich />);
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.design.mdLightbox") }),
    );
    fireEvent.keyDown(window, { key: "Escape" });
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.design.filesPreview") }),
    );
    fireEvent.keyDown(window, { key: "Escape" });
    expect(document.querySelector(".overlay")).toBeNull();
  });
});
