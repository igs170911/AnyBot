import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { StepLine } from "../../lib/chatTypes";
import { ApiError } from "../../lib/request";
import { WidgetActions } from "../../ui/markdown/widget/WidgetActions";
import { appCalls, McpAppCards } from "./McpAppCards";

const api = vi.hoisted(() => ({
  page: vi.fn(),
  call: vi.fn(),
  read: vi.fn(),
  context: vi.fn(),
}));
vi.mock("../../lib/api/mcpApp", () => ({ mcpAppApi: api }));

const detail = {
  kind: "mcp_app" as const,
  server_id: 7,
  server: "fake",
  tool: "show_counter",
  resource_uri: "ui://counter/app.html",
  args: { start: 2 },
  result: { content: [], structuredContent: { count: 2 } },
};

function step(over: Partial<StepLine> = {}): StepLine {
  return {
    id: "c1",
    name: "mcp__fake__show_counter",
    args: { start: 2 },
    state: "done",
    result: "count is 2",
    detail,
    duration_ms: 3,
    seq: 1,
    ...over,
  } as StepLine;
}

beforeEach(() => {
  api.page.mockResolvedValue({
    html: "<!doctype html><p>app</p>",
    csp: null,
    permissions: null,
    prefers_border: true,
    tool: { name: "show_counter" },
  });
});
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

async function shown(send = vi.fn()) {
  const view = render(
    <WidgetActions.Provider value={{ send }}>
      <McpAppCards steps={[step()]} threadId={5} />
    </WidgetActions.Provider>,
  );
  const frame = await waitFor(() => {
    const f = view.container.querySelector("iframe");
    if (!f) throw new Error("no frame yet");
    return f as HTMLIFrameElement;
  });
  const win = frame.contentWindow as Window;
  const posted = vi.spyOn(win, "postMessage");
  const from = (data: unknown) =>
    act(() => {
      window.dispatchEvent(new MessageEvent("message", { data, source: win }));
    });
  return { view, frame, win, posted, from, send };
}

describe("McpAppCards", () => {
  it("lists_only_finished_calls_of_tools_with_a_screen", () => {
    expect(appCalls([step({ state: "running" })])).toEqual([]);
    expect(appCalls([step({ detail: null })])).toEqual([]);
    const failed = appCalls([
      step({
        state: "stopped",
        result: "stopped",
        detail: { ...detail, result: null },
      }),
    ]);
    expect(failed[0]?.cancelled).toBe("stopped");
    expect(appCalls([step()])[0]?.cancelled).toBeUndefined();
  });

  it("draws_the_server_page_in_an_opaque_sandbox_with_its_csp", async () => {
    const { frame, view } = await shown();
    expect(api.page).toHaveBeenCalledWith(
      7,
      "ui://counter/app.html",
      "show_counter",
    );
    expect(frame.getAttribute("sandbox")).toBe("allow-scripts");
    expect(frame.getAttribute("allow")).toBeNull();
    const doc = frame.getAttribute("srcdoc") ?? "";
    expect(doc).toContain("Content-Security-Policy");
    expect(doc).toContain("connect-src 'none'");
    expect(doc).toContain("<p>app</p>");
    expect(view.getByText("fake · show_counter")).toBeTruthy();
  });

  it("hands_over_input_and_result_and_asks_before_a_tool_that_changes_things", async () => {
    const s = await shown();
    s.from({ jsonrpc: "2.0", id: 1, method: "ui/initialize", params: {} });
    await waitFor(() => expect(s.posted).toHaveBeenCalledTimes(1));
    s.from({ jsonrpc: "2.0", method: "ui/notifications/initialized" });
    await waitFor(() => expect(s.posted).toHaveBeenCalledTimes(3));
    const methods = s.posted.mock.calls.map(
      (c) => (c[0] as { method?: string }).method,
    );
    expect(methods.slice(1)).toEqual([
      "ui/notifications/tool-input",
      "ui/notifications/tool-result",
    ]);
    api.call
      .mockRejectedValueOnce(
        new ApiError(409, "needs yes", "mcp_app_confirm", {
          tool: "bump",
          approval_token: "tok-123",
        }),
      )
      .mockResolvedValueOnce({ structuredContent: { count: 3 } });
    s.from({
      jsonrpc: "2.0",
      id: 2,
      method: "tools/call",
      params: { name: "bump", arguments: { by: 2 } },
    });
    const allow = await screen.findByRole("button", { name: "這次允許" });
    expect(screen.getByText("這個畫面要執行 bump")).toBeTruthy();
    expect(screen.getByText(/"by": 2/)).toBeTruthy();
    fireEvent.click(allow);
    await waitFor(() =>
      expect(api.call).toHaveBeenLastCalledWith(7, {
        tool: "bump",
        arguments: { by: 2 },
        thread_id: 5,
        approval_token: "tok-123",
      }),
    );
    await waitFor(() =>
      expect(s.posted).toHaveBeenLastCalledWith(
        { jsonrpc: "2.0", id: 2, result: { structuredContent: { count: 3 } } },
        "*",
      ),
    );
    // saying no answers the screen with an error
    api.call.mockRejectedValueOnce(
      new ApiError(409, "needs yes", "mcp_app_confirm", {
        tool: "bump",
        approval_token: "tok-456",
      }),
    );
    s.from({
      jsonrpc: "2.0",
      id: 3,
      method: "tools/call",
      params: { name: "bump" },
    });
    fireEvent.click(await screen.findByRole("button", { name: "取消" }));
    await waitFor(() =>
      expect(s.posted).toHaveBeenLastCalledWith(
        expect.objectContaining({ id: 3, error: expect.anything() }),
        "*",
      ),
    );
  });

  it("sends_a_message_only_after_the_person_used_the_screen_and_resizes", async () => {
    const s = await shown();
    const msg = { role: "user", content: [{ type: "text", text: "計數是 3" }] };
    s.from({ jsonrpc: "2.0", id: 1, method: "ui/message", params: msg });
    await waitFor(() => expect(s.posted).toHaveBeenCalled());
    expect(s.send).not.toHaveBeenCalled();
    s.frame.focus();
    s.from({ jsonrpc: "2.0", id: 2, method: "ui/message", params: msg });
    await waitFor(() => expect(s.send).toHaveBeenCalledWith("計數是 3"));
    s.from({
      jsonrpc: "2.0",
      method: "ui/notifications/size-changed",
      params: { height: 300 },
    });
    expect(s.frame.style.height).toBe("300px");
    s.from({
      jsonrpc: "2.0",
      method: "ui/notifications/size-changed",
      params: { height: 99999 },
    });
    expect(s.frame.style.height).toBe("1600px");
    api.context.mockResolvedValue({ ok: true });
    s.from({
      jsonrpc: "2.0",
      id: 4,
      method: "ui/update-model-context",
      params: { content: [{ type: "text", text: "n" }] },
    });
    await waitFor(() =>
      expect(api.context).toHaveBeenCalledWith(5, {
        server_id: 7,
        tool: "show_counter",
        content: [{ type: "text", text: "n" }],
        structuredContent: undefined,
      }),
    );
  });

  // the page may speak as soon as its frame is there: waiting for the next paint to listen loses its first words
  it("hears_a_screen_that_speaks_the_moment_its_frame_is_there", async () => {
    let posted: ReturnType<typeof vi.spyOn> | null = null;
    const speak = () => {
      const win = document.querySelector("iframe")?.contentWindow;
      if (!win || posted) return;
      posted = vi.spyOn(win, "postMessage").mockImplementation(() => {});
      const data = {
        jsonrpc: "2.0",
        id: 1,
        method: "ui/initialize",
        params: {},
      };
      window.dispatchEvent(new MessageEvent("message", { data, source: win }));
    };
    render(
      <Profiler id="chat" onRender={speak}>
        <McpAppCards steps={[step()]} threadId={5} />
      </Profiler>,
    );
    await waitFor(() => expect(posted).not.toBeNull());
    await waitFor(() =>
      expect(posted).toHaveBeenCalledWith(
        expect.objectContaining({ id: 1, result: expect.anything() }),
        "*",
      ),
    );
  });

  it("goes_full_screen_when_the_screen_asks_and_shows_a_failed_page", async () => {
    const s = await shown();
    s.from({
      jsonrpc: "2.0",
      id: 1,
      method: "ui/request-display-mode",
      params: { mode: "fullscreen" },
    });
    // the screen's message goes through a frame: slower under coverage than the 1 s default
    await waitFor(
      () =>
        expect(
          s.view.container.querySelector(".md-diagram.full"),
        ).not.toBeNull(),
      { timeout: 5000 },
    );
    cleanup();
    api.page.mockRejectedValueOnce(new Error("gone"));
    render(<McpAppCards steps={[step()]} threadId={5} />);
    expect(await screen.findByText("畫面打不開：gone")).toBeTruthy();
  });
});
