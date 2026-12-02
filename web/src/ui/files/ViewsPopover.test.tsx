import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { TickButton } from "./ViewsPopover";

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const tick = (name: string) => screen.getByRole("button", { name });

describe("TickButton", () => {
  // FR-out-8
  it("labels_sent_or_seen_by_whether_a_device_opened_it", () => {
    fakeApi();
    render(<TickButton id="a" viewed={false} />);
    expect(tick(t("outputs.sent")).getAttribute("aria-expanded")).toBe("false");
    cleanup();
    render(<TickButton id="a" viewed={true} />);
    expect(tick(t("outputs.seen"))).toBeTruthy();
  });

  // FR-out-8
  it("opens_a_list_of_devices_that_opened_the_file", async () => {
    const api = fakeApi({
      "GET /files/:id": {
        file: {},
        views: [{ device: "手機", at_ms: Date.now() }],
      },
    });
    render(<TickButton id="f1" viewed={true} />);
    fireEvent.click(tick(t("outputs.seen")));
    expect(
      screen.getByRole("dialog", { name: t("outputs.seenBy") }),
    ).toBeTruthy();
    expect(screen.getByText(t("outputs.preview.loading"))).toBeTruthy();
    expect(await screen.findByText("手機")).toBeTruthy();
    expect(api.calls[0].path).toBe("/files/f1");
  });

  it("says_nobody_opened_it_when_the_list_is_empty_or_unreadable", async () => {
    fakeApi({ "GET /files/:id": { file: {}, views: [] } });
    render(<TickButton id="f1" viewed={false} />);
    fireEvent.click(tick(t("outputs.sent")));
    expect(await screen.findByText(t("outputs.notSeen"))).toBeTruthy();
    cleanup();
    fakeApi({ "GET /files/:id": () => reply(500, {}) });
    render(<TickButton id="f1" viewed={false} />);
    fireEvent.click(tick(t("outputs.sent")));
    expect(await screen.findByText(t("outputs.notSeen"))).toBeTruthy();
  });

  it("clicking_again_outside_or_escape_closes_it", async () => {
    fakeApi({ "GET /files/:id": { file: {}, views: [] } });
    render(<TickButton id="f1" viewed={false} />);
    const dlg = () => screen.queryByRole("dialog");
    fireEvent.click(tick(t("outputs.sent")));
    await waitFor(() => expect(dlg()).toBeTruthy());
    fireEvent.mouseDown(dlg() as HTMLElement);
    expect(dlg()).toBeTruthy();
    fireEvent.mouseDown(document.body);
    expect(dlg()).toBeNull();
    fireEvent.click(tick(t("outputs.sent")));
    fireEvent.keyDown(document, { key: "a" });
    expect(dlg()).toBeTruthy();
    fireEvent.keyDown(document, { key: "Escape" });
    expect(dlg()).toBeNull();
    fireEvent.click(tick(t("outputs.sent")));
    fireEvent.click(tick(t("outputs.sent")));
    expect(dlg()).toBeNull();
  });
});
