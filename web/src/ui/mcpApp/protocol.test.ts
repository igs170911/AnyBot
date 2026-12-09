import { describe, expect, it, vi } from "vitest";
import {
  AppHost,
  ERR,
  type HostDeps,
  linkOk,
  messageText,
  PROTOCOL_VERSION,
  parse,
} from "./protocol";

const flush = () => new Promise((r) => setTimeout(r, 0));

function setup(over: Partial<HostDeps> = {}) {
  const win = {} as Window;
  const sent: Record<string, unknown>[] = [];
  const deps: HostDeps = {
    frame: () => win,
    post: (m) => sent.push(m as Record<string, unknown>),
    hostInfo: { name: "AnyBot", version: "2" },
    context: () => ({ theme: "light", displayMode: "inline" }),
    toolInput: { start: 2 },
    toolResult: { content: [], structuredContent: { count: 2 } },
    callTool: vi.fn(async () => ({ structuredContent: { count: 3 } })),
    readResource: vi.fn(async () => ({ contents: [] })),
    message: vi.fn(() => true),
    openLink: vi.fn(() => true),
    displayMode: vi.fn((m) => m),
    updateContext: vi.fn(async () => undefined),
    resize: vi.fn(),
    ...over,
  };
  const host = new AppHost(deps);
  const from = (data: unknown) => host.receive(win, data);
  const req = (id: number, method: string, params: unknown = {}) =>
    from({ jsonrpc: "2.0", id, method, params });
  const note = (method: string, params: unknown = {}) =>
    from({ jsonrpc: "2.0", method, params });
  const answer = (id: number) => sent.find((m) => m.id === id);
  const code = (id: number) =>
    (answer(id)?.error as { code?: number } | undefined)?.code;
  return { host, deps, sent, win, from, req, note, answer, code };
}

describe("AppHost", () => {
  it("answers_initialize_and_sends_nothing_of_its_own_before_initialized", async () => {
    const s = setup({ sandbox: { csp: {} } });
    s.host.contextChanged({ theme: "dark" });
    s.host.teardown("x");
    expect(s.sent).toEqual([]);
    s.req(1, "ui/initialize", {
      appInfo: { name: "a", version: "1" },
      appCapabilities: {},
      protocolVersion: PROTOCOL_VERSION,
    });
    await flush();
    const r = s.answer(1)?.result as Record<string, Record<string, unknown>>;
    expect(r.protocolVersion).toBe(PROTOCOL_VERSION);
    expect(r.hostInfo).toEqual({ name: "AnyBot", version: "2" });
    expect(r.hostCapabilities).toMatchObject({
      openLinks: {},
      serverTools: {},
      serverResources: {},
      logging: {},
      sandbox: { csp: {} },
    });
    expect(r.hostContext.theme).toBe("light");
    // still nothing but the answer
    expect(s.sent).toHaveLength(1);
    expect(s.host.initialized).toBe(false);
  });

  it("sends_tool_input_then_tool_result_once_after_initialized", () => {
    const s = setup();
    s.note("ui/notifications/initialized");
    s.note("ui/notifications/initialized");
    expect(s.sent.map((m) => m.method)).toEqual([
      "ui/notifications/tool-input",
      "ui/notifications/tool-result",
    ]);
    expect(s.sent[0]?.params).toEqual({ arguments: { start: 2 } });
    expect(s.sent[1]?.params).toEqual({
      content: [],
      structuredContent: { count: 2 },
    });
    s.host.contextChanged({ theme: "dark" });
    expect(s.sent[2]).toEqual({
      jsonrpc: "2.0",
      method: "ui/notifications/host-context-changed",
      params: { theme: "dark" },
    });
    s.host.teardown("closed");
    expect(s.sent[3]).toMatchObject({
      method: "ui/resource-teardown",
      params: { reason: "closed" },
    });
  });

  it("says_cancelled_when_the_call_has_no_result", () => {
    const s = setup({ toolResult: null, cancelReason: "stopped" });
    s.note("ui/notifications/initialized");
    expect(s.sent[1]).toMatchObject({
      method: "ui/notifications/tool-cancelled",
      params: { reason: "stopped" },
    });
  });

  it("ignores_other_windows_and_malformed_messages", () => {
    const s = setup();
    expect(
      s.host.receive(
        {},
        { jsonrpc: "2.0", method: "ui/notifications/initialized" },
      ),
    ).toBe(false);
    expect(s.from({ method: "ping", id: 1 })).toBe(false);
    expect(s.from({ jsonrpc: "2.0", id: {}, method: "ping" })).toBe(false);
    expect(s.from({ jsonrpc: "2.0", id: 1, method: 5 })).toBe(false);
    expect(s.from({ jsonrpc: "2.0", id: 1, method: "ping", params: [] })).toBe(
      false,
    );
    expect(s.from("text")).toBe(false);
    expect(s.sent).toEqual([]);
    const gone = new AppHost({ ...setup().deps, frame: () => null });
    expect(gone.receive(null, { jsonrpc: "2.0", method: "x" })).toBe(false);
  });

  it("routes_tool_calls_and_resource_reads_and_reports_failures", async () => {
    const callTool = vi
      .fn()
      .mockResolvedValueOnce({ structuredContent: { count: 3 } })
      .mockRejectedValueOnce(new Error("the person said no"));
    const s = setup({ callTool });
    s.req(1, "tools/call", { name: "peek" });
    s.req(2, "tools/call", { name: "bump", arguments: { by: 1 } });
    s.req(3, "tools/call", { arguments: {} });
    s.req(4, "tools/call", { name: "x", arguments: [1] });
    s.req(5, "resources/read", { uri: "ui://a" });
    s.req(6, "resources/read", {});
    await flush();
    expect(callTool).toHaveBeenNthCalledWith(1, "peek", {});
    expect(callTool).toHaveBeenNthCalledWith(2, "bump", { by: 1 });
    expect(s.answer(1)?.result).toEqual({ structuredContent: { count: 3 } });
    expect(s.answer(2)?.error).toEqual({
      code: ERR.failed,
      message: "the person said no",
    });
    expect(s.code(3)).toBe(ERR.invalidParams);
    expect(s.code(4)).toBe(ERR.invalidParams);
    expect(s.answer(5)?.result).toEqual({ contents: [] });
    expect(s.code(6)).toBe(ERR.invalidParams);
  });

  it("sends_ui_message_text_as_the_person_and_only_user_text", async () => {
    const message = vi
      .fn()
      .mockReturnValueOnce(true)
      .mockReturnValueOnce(false);
    const s = setup({ message });
    s.req(1, "ui/message", {
      role: "user",
      content: [{ type: "text", text: "計數是 3" }],
    });
    s.req(2, "ui/message", { role: "assistant", content: [] });
    s.req(3, "ui/message", { role: "user", content: [{ type: "image" }] });
    s.req(4, "ui/message", {
      role: "user",
      content: { type: "text", text: "b" },
    });
    await flush();
    expect(message).toHaveBeenNthCalledWith(1, "計數是 3");
    expect(s.answer(1)?.result).toEqual({});
    expect(s.code(2)).toBe(ERR.invalidParams);
    expect(s.code(3)).toBe(ERR.invalidParams);
    expect(s.code(4)).toBe(ERR.failed);
  });

  it("resizes_opens_links_switches_modes_and_keeps_context", async () => {
    const s = setup();
    s.note("ui/notifications/size-changed", { height: 320, width: 500 });
    s.note("ui/notifications/size-changed", { height: -1 });
    expect(s.deps.resize).toHaveBeenNthCalledWith(1, 320, 500);
    expect(s.deps.resize).toHaveBeenNthCalledWith(2, undefined, undefined);
    s.req(1, "ui/open-link", { url: "https://example.com/a" });
    s.req(2, "ui/open-link", { url: "javascript:alert(1)" });
    s.req(3, "ui/initialize", {
      appCapabilities: { availableDisplayModes: ["inline", "fullscreen"] },
    });
    s.req(4, "ui/request-display-mode", { mode: "fullscreen" });
    s.req(5, "ui/request-display-mode", { mode: "huge" });
    s.req(6, "ui/update-model-context", {
      content: [{ type: "text", text: "n=3" }],
      structuredContent: { n: 3 },
    });
    s.req(7, "ui/update-model-context", { content: "no" });
    s.req(8, "ping");
    s.req(9, "sampling/createMessage");
    await flush();
    expect(s.deps.openLink).toHaveBeenCalledTimes(1);
    expect(s.code(2)).toBe(ERR.invalidParams);
    expect(s.deps.displayMode).toHaveBeenCalledWith("fullscreen", [
      "inline",
      "fullscreen",
    ]);
    expect(s.answer(4)?.result).toEqual({ mode: "fullscreen" });
    expect(s.code(5)).toBe(ERR.invalidParams);
    expect(s.deps.updateContext).toHaveBeenCalledWith({
      content: [{ type: "text", text: "n=3" }],
      structuredContent: { n: 3 },
    });
    expect(s.code(7)).toBe(ERR.invalidParams);
    expect(s.answer(8)?.result).toEqual({});
    expect(s.code(9)).toBe(ERR.noMethod);
    const log = vi.fn();
    const l = setup({ log });
    l.note("notifications/message", { level: "info", data: "x" });
    expect(log).toHaveBeenCalledWith({ level: "info", data: "x" });
  });
});

describe("helpers", () => {
  it("parse_link_and_text", () => {
    expect(parse({ jsonrpc: "2.0", method: "a" })).not.toBeNull();
    expect(parse(null)).toBeNull();
    expect(linkOk("http://x")).toBe(true);
    expect(linkOk("ftp://x")).toBe(false);
    expect(linkOk("not a url")).toBe(false);
    expect(linkOk(5)).toBe(false);
    expect(
      messageText([
        { type: "text", text: "a" },
        { type: "text", text: "b" },
      ]),
    ).toBe("a\nb");
  });
});
