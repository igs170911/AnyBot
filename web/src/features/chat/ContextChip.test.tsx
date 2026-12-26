import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { stubBrowser } from "../../lib/chatKit.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { CONTEXT_SLOT, ContextChip, levelOf } from "./ContextChip";
import { LONG_PRESS_MS, SendButtons } from "./SendButtons";

let restore = () => {};
let slot: HTMLElement;
beforeEach(() => {
  restore = stubBrowser();
  slot = document.createElement("div");
  slot.id = CONTEXT_SLOT;
  document.body.appendChild(slot);
});
afterEach(() => {
  cleanup();
  slot.remove();
  restore();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const info = (percent: number, over = {}) => ({
  tokens: 1234,
  window: 10000,
  percent,
  start_pct: 70,
  stop_pct: 90,
  full_pct: 90,
  own: false,
  summarized: false,
  ...over,
});

describe("levelOf", () => {
  it("is_ok_long_or_full_by_the_thresholds", () => {
    expect(levelOf(info(10))).toBe("ok");
    expect(levelOf(info(70))).toBe("long");
    expect(levelOf(info(95))).toBe("full");
    // a model that reads far more than where tidying starts is not full there
    const large = { start_pct: 10, stop_pct: 17, full_pct: 85 };
    expect(levelOf(info(28, large))).toBe("long");
    expect(levelOf(info(85, large))).toBe("full");
  });
});

describe("ContextChip", () => {
  const chip = (busy = false, refresh = "a") => (
    <ContextChip threadId={4} refresh={refresh} busy={busy} />
  );

  it("leaves_the_tidying_to_an_agent_that_reports_its_own_length", async () => {
    fakeApi({ "GET /threads/:id/context": info(6, { own: true }) });
    render(chip());
    fireEvent.click(
      await screen.findByLabelText(`${t("chat.context.label")} 6%`),
    );
    expect(screen.getByText(t("chat.context.own"))).toBeTruthy();
    expect(screen.queryByText(t("chat.context.summarize"))).toBeNull();
  });

  it("shows_the_percentage_in_the_header_slot_and_opens_the_panel", async () => {
    fakeApi({ "GET /threads/:id/context": info(42) });
    render(chip());
    const btn = await screen.findByLabelText(`${t("chat.context.label")} 42%`);
    expect(slot.contains(btn)).toBe(true);
    expect(slot.querySelector(".ctx")?.getAttribute("data-level")).toBe("ok");
    fireEvent.click(btn);
    const dlg = screen.getByRole("dialog");
    expect(dlg.textContent).toContain("1,234");
    expect(dlg.textContent).toContain("10,000");
  });

  it("escape_and_outside_press_close_the_panel", async () => {
    fakeApi({ "GET /threads/:id/context": info(42, { summarized: true }) });
    render(chip());
    const btn = await screen.findByLabelText(`${t("chat.context.label")} 42%`);
    fireEvent.click(btn);
    expect(screen.getByText(t("chat.context.done"))).not.toBeNull();
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.click(btn);
    fireEvent.pointerDown(screen.getByRole("dialog"));
    expect(screen.queryByRole("dialog")).not.toBeNull();
    fireEvent.pointerDown(document.body);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("summarize_calls_the_server_and_shows_the_new_length", async () => {
    const api = fakeApi({
      "GET /threads/:id/context": info(80),
      "POST /threads/:id/summarize": () => {
        api.on("GET /threads/:id/context", info(15));
        return { ok: true };
      },
    });
    render(chip());
    fireEvent.click(
      await screen.findByLabelText(`${t("chat.context.label")} 80%`),
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("chat.context.summarize") }),
    );
    await waitFor(() =>
      expect(slot.querySelector(".ctx-pct")?.textContent).toBe(
        `${t("chat.context.short")} 15%`,
      ),
    );
    expect(api.called("POST /threads/:id/summarize")[0].path).toBe(
      "/threads/4/summarize",
    );
  });

  it("a_failed_summary_shows_the_reason", async () => {
    fakeApi({
      "GET /threads/:id/context": info(80),
      "POST /threads/:id/summarize": () => reply(500, { error: "boom" }),
    });
    render(chip());
    fireEvent.click(
      await screen.findByLabelText(`${t("chat.context.label")} 80%`),
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("chat.context.summarize") }),
    );
    await screen.findByRole("alert");
  });

  it("the_summary_button_waits_while_a_turn_runs", async () => {
    fakeApi({ "GET /threads/:id/context": info(80) });
    render(chip(true));
    fireEvent.click(
      await screen.findByLabelText(`${t("chat.context.label")} 80%`),
    );
    const go = screen.getByRole("button", {
      name: t("chat.context.summarize"),
    }) as HTMLButtonElement;
    expect(go.disabled).toBe(true);
  });

  it("renders_nothing_without_the_slot_or_when_the_read_fails", async () => {
    slot.remove();
    fakeApi({ "GET /threads/:id/context": info(10) });
    const { container } = render(chip());
    await act(async () => {});
    expect(container.textContent).toBe("");
    document.body.appendChild(slot);
    cleanup();
    fakeApi({ "GET /threads/:id/context": () => reply(500, {}) });
    render(chip());
    await act(async () => {});
    expect(slot.textContent).toBe("");
  });

  it("refresh_reads_the_length_again", async () => {
    const api = fakeApi({ "GET /threads/:id/context": info(10) });
    const { rerender } = render(chip(false, "a"));
    await screen.findByLabelText(`${t("chat.context.label")} 10%`);
    rerender(chip(false, "b"));
    await waitFor(() =>
      expect(api.called("GET /threads/:id/context")).toHaveLength(2),
    );
    expect(api.called("GET /threads/:id/context")[1].url.search).toBe("?r=b");
  });
});

describe("SendButtons touch", () => {
  const touch = (type: string) => ({ pointerType: "touch", type });

  it("a_long_touch_waits_for_the_turn_and_the_following_click_does_not_also_interject", () => {
    vi.useFakeTimers();
    const onSend = vi.fn();
    render(<SendButtons running has onSend={onSend} onStop={() => {}} />);
    const send = screen.getByLabelText(t("chat.composer.interject"));
    fireEvent.pointerDown(send, touch("pointerdown"));
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS + 1);
    });
    fireEvent.pointerUp(send);
    fireEvent.click(send);
    expect(onSend.mock.calls).toEqual([["queue"]]);
  });

  it("a_short_touch_interjects", () => {
    vi.useFakeTimers();
    const onSend = vi.fn();
    render(<SendButtons running has onSend={onSend} onStop={() => {}} />);
    const send = screen.getByLabelText(t("chat.composer.interject"));
    fireEvent.pointerDown(send, touch("pointerdown"));
    fireEvent.pointerUp(send);
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS + 1);
    });
    fireEvent.click(send);
    expect(onSend.mock.calls).toEqual([["now"]]);
  });

  it("escape_and_outside_clicks_close_the_more_ways_menu", () => {
    render(<SendButtons running has onSend={() => {}} onStop={() => {}} />);
    const more = screen.getByLabelText(t("chat.composer.moreWays"));
    fireEvent.click(more);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    fireEvent.click(more);
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("menu")).toBeNull();
  });
});
