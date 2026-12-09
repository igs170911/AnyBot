/**
 * The host side of the MCP Apps protocol (`io.modelcontextprotocol/ui`, 2026-01-26): JSON-RPC 2.0 over
 * postMessage with one screen's iframe. Plain logic with no React, so it can be tested on its own; the frame
 * component gives it what it needs (`HostDeps`).
 */

export const PROTOCOL_VERSION = "2026-01-26";

export type DisplayMode = "inline" | "fullscreen" | "pip";
/** A `tools/call` result (content, structuredContent, isError, _meta). */
export type CallResult = Record<string, unknown>;

/** JSON-RPC error codes the host answers with. */
export const ERR = {
  invalidParams: -32602,
  noMethod: -32601,
  failed: -32000,
} as const;

/** What the host does for a screen; each request of the screen ends in one of these. */
export type HostDeps = {
  /** The iframe's window: messages from anywhere else are ignored. */
  frame: () => Window | null | undefined;
  /** Post a message into the iframe. */
  post: (message: unknown) => void;
  hostInfo: { name: string; version: string };
  /** The host context as it is now (theme, styles, display mode, sizes…). */
  context: () => Record<string, unknown>;
  /** `hostCapabilities.sandbox`: the CSP and permissions the page got. */
  sandbox?: Record<string, unknown>;
  /** The arguments the Bot called the tool with. */
  toolInput: Record<string, unknown>;
  /** The tool's result; `null` when the call ended without one (`tool-cancelled`). */
  toolResult: CallResult | null;
  cancelReason?: string;
  /** Call a tool of the screen's own server; rejects with the reason. */
  callTool: (
    name: string,
    args: Record<string, unknown>,
  ) => Promise<CallResult>;
  readResource: (uri: string) => Promise<unknown>;
  /** Send text as the person's message; false when it was not sent. */
  message: (text: string) => boolean;
  /** Open an http(s) address; false when it was not opened. */
  openLink: (url: string) => boolean;
  /** Switch the display mode if allowed; the mode it is in afterwards. */
  displayMode: (mode: DisplayMode, appModes?: string[]) => DisplayMode;
  updateContext: (params: {
    content?: unknown[];
    structuredContent?: Record<string, unknown>;
  }) => Promise<void>;
  /** The screen's content size changed. */
  resize: (height: number | undefined, width: number | undefined) => void;
  /** `notifications/message` (a log line of the screen). */
  log?: (params: unknown) => void;
};

type Id = string | number;
type Msg = { jsonrpc: "2.0"; id?: Id; method?: string; params?: unknown };

class RpcError extends Error {
  readonly code: number;
  constructor(code: number, message: string) {
    super(message);
    this.code = code;
  }
}

const isObj = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);
const isId = (v: unknown): v is Id =>
  typeof v === "string" || (typeof v === "number" && Number.isFinite(v));
const MODES: DisplayMode[] = ["inline", "fullscreen", "pip"];

/** A well-formed JSON-RPC 2.0 message, or null. */
export function parse(data: unknown): Msg | null {
  if (!isObj(data) || data.jsonrpc !== "2.0") return null;
  if (data.id !== undefined && !isId(data.id)) return null;
  if (data.method !== undefined && typeof data.method !== "string") return null;
  if (data.params !== undefined && !isObj(data.params)) return null;
  return data as Msg;
}

/** The text of a `ui/message` content (a list of blocks, or one block as an older draft had it). */
export function messageText(content: unknown): string {
  const blocks = Array.isArray(content) ? content : [content];
  return blocks
    .filter(isObj)
    .filter((b) => b.type === "text" && typeof b.text === "string")
    .map((b) => b.text as string)
    .join("\n")
    .trim();
}

/** An address a screen may open: http or https only. */
export function linkOk(url: unknown): url is string {
  if (typeof url !== "string") return false;
  try {
    const u = new URL(url);
    return u.protocol === "http:" || u.protocol === "https:";
  } catch {
    return false;
  }
}

export class AppHost {
  private readonly deps: HostDeps;
  private ready = false;
  private appModes: string[] | undefined;
  private nextId = 1;

  constructor(deps: HostDeps) {
    this.deps = deps;
  }

  /** The screen said it is initialized: only from then on does the host send it anything of its own. */
  get initialized(): boolean {
    return this.ready;
  }

  /** A message event from the window: true when it was the screen's and was taken. */
  receive(source: unknown, data: unknown): boolean {
    const frame = this.deps.frame();
    if (!frame || source !== frame) return false;
    const m = parse(data);
    if (!m) return false;
    if (m.method === undefined) return true; // an answer to our teardown: nothing waits for it
    if (m.id === undefined) this.notification(m.method, m.params);
    else void this.request(m.id, m.method, m.params ?? {});
    return true;
  }

  /** Tell the screen what changed in the host context (theme, display mode, size). */
  contextChanged(partial: Record<string, unknown>) {
    if (!this.ready) return;
    this.notify("ui/notifications/host-context-changed", partial);
  }

  /** The screen is going away; nothing waits for its answer. */
  teardown(reason: string) {
    if (!this.ready) return;
    const id = `host-${this.nextId++}`;
    this.deps.post({
      jsonrpc: "2.0",
      id,
      method: "ui/resource-teardown",
      params: { reason },
    });
  }

  private notify(method: string, params: unknown) {
    this.deps.post({ jsonrpc: "2.0", method, params });
  }

  private notification(method: string, params: unknown) {
    const p = isObj(params) ? params : {};
    if (method === "ui/notifications/initialized") {
      if (this.ready) return;
      this.ready = true;
      this.notify("ui/notifications/tool-input", {
        arguments: this.deps.toolInput,
      });
      if (this.deps.toolResult)
        this.notify("ui/notifications/tool-result", this.deps.toolResult);
      else
        this.notify("ui/notifications/tool-cancelled", {
          reason: this.deps.cancelReason ?? "",
        });
    } else if (method === "ui/notifications/size-changed") {
      const size = (v: unknown) =>
        typeof v === "number" && Number.isFinite(v) && v >= 0 ? v : undefined;
      this.deps.resize(size(p.height), size(p.width));
    } else if (method === "notifications/message") {
      this.deps.log?.(p);
    }
  }

  private async request(id: Id, method: string, params: unknown) {
    try {
      const result = await this.answer(method, isObj(params) ? params : {});
      this.deps.post({ jsonrpc: "2.0", id, result });
    } catch (e) {
      const code = e instanceof RpcError ? e.code : ERR.failed;
      const message = e instanceof Error ? e.message : String(e);
      this.deps.post({ jsonrpc: "2.0", id, error: { code, message } });
    }
  }

  private answer(
    method: string,
    p: Record<string, unknown>,
  ): Promise<unknown> | unknown {
    switch (method) {
      case "ui/initialize":
        return this.initialize(p);
      case "ping":
        return {};
      case "tools/call":
        return this.callTool(p);
      case "resources/read":
        if (typeof p.uri !== "string")
          throw new RpcError(ERR.invalidParams, "uri is required");
        return this.deps.readResource(p.uri);
      case "ui/message":
        return this.message(p);
      case "ui/open-link":
        if (!linkOk(p.url))
          throw new RpcError(ERR.invalidParams, "only http and https links");
        if (!this.deps.openLink(p.url))
          throw new RpcError(ERR.failed, "link not opened");
        return {};
      case "ui/request-display-mode":
        if (!MODES.includes(p.mode as DisplayMode))
          throw new RpcError(ERR.invalidParams, "unknown mode");
        return {
          mode: this.deps.displayMode(p.mode as DisplayMode, this.appModes),
        };
      case "ui/update-model-context":
        return this.updateContext(p);
      default:
        throw new RpcError(ERR.noMethod, `method not found: ${method}`);
    }
  }

  private initialize(p: Record<string, unknown>) {
    const caps = isObj(p.appCapabilities) ? p.appCapabilities : {};
    const modes = caps.availableDisplayModes;
    this.appModes = Array.isArray(modes)
      ? modes.filter((m): m is string => typeof m === "string")
      : undefined;
    return {
      protocolVersion: PROTOCOL_VERSION,
      hostInfo: this.deps.hostInfo,
      hostCapabilities: {
        openLinks: {},
        serverTools: {},
        serverResources: {},
        logging: {},
        updateModelContext: { text: {}, structuredContent: {} },
        message: { text: {} },
        ...(this.deps.sandbox ? { sandbox: this.deps.sandbox } : {}),
      },
      hostContext: this.deps.context(),
    };
  }

  private callTool(p: Record<string, unknown>) {
    if (typeof p.name !== "string" || !p.name)
      throw new RpcError(ERR.invalidParams, "name is required");
    if (p.arguments !== undefined && !isObj(p.arguments))
      throw new RpcError(ERR.invalidParams, "arguments must be an object");
    return this.deps.callTool(p.name, p.arguments ?? {});
  }

  private message(p: Record<string, unknown>) {
    if (p.role !== "user")
      throw new RpcError(ERR.invalidParams, "only role user");
    const text = messageText(p.content);
    if (!text) throw new RpcError(ERR.invalidParams, "no text");
    if (!this.deps.message(text))
      throw new RpcError(ERR.failed, "message not sent");
    return {};
  }

  private async updateContext(p: Record<string, unknown>) {
    if (p.content !== undefined && !Array.isArray(p.content))
      throw new RpcError(ERR.invalidParams, "content must be a list");
    if (p.structuredContent !== undefined && !isObj(p.structuredContent))
      throw new RpcError(
        ERR.invalidParams,
        "structuredContent must be an object",
      );
    await this.deps.updateContext({
      content: p.content,
      structuredContent: p.structuredContent,
    });
    return {};
  }
}
