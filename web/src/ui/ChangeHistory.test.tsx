import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import type { Change, ServerEvent } from "../lib/api";
import { fakeApi, reply } from "../lib/fakeApi.testutil";

let tap: (e: ServerEvent) => void = () => {};
vi.mock("../lib/eventStream", () => ({
  onServerEvent: (fn: (e: ServerEvent) => void) => {
    tap = fn;
    return () => {};
  },
}));

import { ChangeHistory } from "./ChangeHistory";
import { currentToasts, resetToasts } from "./toastStore";

afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const change = (over: Partial<Change>): Change => ({
  seq: 1,
  at_ms: Date.UTC(2026, 0, 2, 3, 4),
  actor: "device-1",
  kind: "field",
  key: "name",
  before: "舊",
  after: "新",
  restorable: true,
  ...over,
});
const open = () =>
  fireEvent.click(screen.getByRole("button", { name: t("ui.history.title") }));

describe("ChangeHistory", () => {
  it("is_closed_until_opened_then_lists_what_changed_from_and_to_and_by_whom", async () => {
    const load = vi.fn().mockResolvedValue([
      change({}),
      change({
        seq: 2,
        key: "pinned",
        kind: "setting",
        label: "釘選",
        actor: "bot:3",
        before: false,
        after: true,
        restorable: false,
      }),
    ]);
    render(<ChangeHistory load={load} reverted={() => {}} />);
    expect(load).not.toHaveBeenCalled();
    open();
    expect(await screen.findByText(t("ui.history.name"))).toBeTruthy();
    expect(screen.getByText("釘選")).toBeTruthy();
    expect(
      screen.getByText(t("ui.history.byBot"), { exact: false }),
    ).toBeTruthy();
    expect(
      screen.getAllByRole("button", { name: /還原|restore/i }).length,
    ).toBeGreaterThanOrEqual(1);
    // only the restorable one has the button
    expect(
      screen.getAllByLabelText(
        t("ui.history.restoreWhat", { what: t("ui.history.name") }),
      ),
    ).toHaveLength(1);
    expect(
      screen.queryByLabelText(t("ui.history.restoreWhat", { what: "釘選" })),
    ).toBeNull();
  });

  it("shows_the_empty_note_and_the_failure_note", async () => {
    const load = vi
      .fn()
      .mockResolvedValueOnce([])
      .mockRejectedValue(new Error("x"));
    const { rerender } = render(
      <ChangeHistory load={load} reverted={() => {}} />,
    );
    open();
    expect(await screen.findByText(t("ui.history.empty0"))).toBeTruthy();
    cleanup();
    render(<ChangeHistory load={load} reverted={() => {}} />);
    open();
    expect(await screen.findByText(t("ui.history.loadFailed"))).toBeTruthy();
    void rerender;
  });

  // FR-bot-23
  it("restoring_a_field_sends_its_key_then_tells_the_page_and_reads_again", async () => {
    const api = fakeApi({ "POST /history/:seq/revert": { ok: true } });
    const load = vi
      .fn()
      .mockResolvedValue([change({ seq: 7, key: "description" })]);
    const reverted = vi.fn();
    render(<ChangeHistory load={load} reverted={reverted} />);
    open();
    fireEvent.click(
      await screen.findByLabelText(
        t("ui.history.restoreWhat", { what: t("ui.history.description") }),
      ),
    );
    await waitFor(() => expect(reverted).toHaveBeenCalledTimes(1));
    const call = api.called("POST /history/:seq/revert")[0];
    expect(call.path).toBe("/history/7/revert");
    expect(call.url.search).toBe("?key=description");
    expect(load).toHaveBeenCalledTimes(2);
  });

  it("restoring_a_setting_sends_no_key_and_a_refusal_changes_nothing", async () => {
    const api = fakeApi({
      "POST /history/:seq/revert": () => reply(409, { error: "已被改過" }),
    });
    const load = vi
      .fn()
      .mockResolvedValue([change({ kind: "models", key: "models" })]);
    const reverted = vi.fn();
    render(<ChangeHistory load={load} reverted={reverted} />);
    open();
    fireEvent.click(
      await screen.findByLabelText(
        t("ui.history.restoreWhat", { what: t("ui.history.models") }),
      ),
    );
    await waitFor(() => expect(currentToasts()[0]?.kind).toBe("error"));
    expect(api.calls[0].url.search).toBe("");
    expect(reverted).not.toHaveBeenCalled();
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("reads_again_on_setting_and_bot_events_only_while_open", async () => {
    const load = vi.fn().mockResolvedValue([]);
    render(<ChangeHistory load={load} reverted={() => {}} />);
    open();
    await waitFor(() => expect(load).toHaveBeenCalledTimes(1));
    act(() => tap({ kind: "setting.changed" } as ServerEvent));
    act(() => tap({ kind: "bot.updated" } as ServerEvent));
    act(() => tap({ kind: "chat.user" } as ServerEvent));
    await waitFor(() => expect(load).toHaveBeenCalledTimes(3));
    open();
    expect(screen.queryByText(t("ui.history.empty0"))).toBeNull();
  });
});
