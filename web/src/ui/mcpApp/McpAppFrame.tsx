/**
 * The screen of an MCP App (`io.modelcontextprotocol/ui`): the server's page in a sandboxed, opaque-origin
 * iframe with the CSP it declared, talking to AnyBot through `AppHost`.
 */
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useT } from "../../i18n";
import { type McpAppPage, mcpAppApi } from "../../lib/api/mcpApp";
import { ApiError } from "../../lib/request";
import { Dialog } from "../Dialog";
import { ErrorNote } from "../ErrorNote";
import { DiagramFrame } from "../markdown/diagram/Frame";
import { useThemeName } from "../markdown/diagram/tokens";
import { Skeleton } from "../Skeleton";
import { buildAllow, buildCsp, withCsp } from "./csp";
import {
  AppHost,
  type CallResult,
  type DisplayMode,
  type HostDeps,
} from "./protocol";
import { appStyles } from "./styles";
import "./mcpApp.css";

/** The tallest a screen grows in the chat. */
export const MAX_HEIGHT = 1600;
/** A screen sends at most one message in this many milliseconds. */
export const SEND_GAP_MS = 1500;
const VERSION = "2";

/** What a call of a tool with a screen left (`detail` of its step). */
export type McpAppCall = {
  server_id: number;
  server: string;
  tool: string;
  resource_uri: string;
  args: Record<string, unknown>;
  result: CallResult | null;
};

const themeOf = (): "light" | "dark" =>
  getComputedStyle(document.documentElement).colorScheme.includes("dark")
    ? "dark"
    : "light";

function useLatest<T>(v: T) {
  const r = useRef(v);
  r.current = v;
  return r;
}

export function McpAppFrame(props: {
  call: McpAppCall;
  /** Why the call ended without a result (the step failed or was stopped). */
  cancelled?: string;
  /** The conversation it is in: tool calls and context are written there. */
  threadId?: number | null;
  /** Send text as the person's message; without it the screen cannot. */
  send?: (text: string) => void;
  /** Where the page comes from (the server, unless a sample gives its own). */
  load?: () => Promise<McpAppPage>;
}) {
  const t = useT();
  const { call } = props;
  const frame = useRef<HTMLIFrameElement>(null);
  const [page, setPage] = useState<McpAppPage | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [height, setHeight] = useState(0);
  const [full, setFull] = useState(false);
  const [asking, setAsking] = useState<{
    tool: string;
    args: Record<string, unknown>;
    answer: (yes: boolean) => void;
  } | null>(null);
  const theme = useThemeName();
  const live = useLatest({ props, full });
  const { server_id: sid, resource_uri: uri, tool } = call;
  /** Read the page; the returned function drops an answer that comes too late. */
  const loadPage = useCallback(() => {
    let on = true;
    const load =
      live.current.props.load ?? (() => mcpAppApi.page(sid, uri, tool));
    setError(null);
    load()
      .then((p) => on && setPage(p))
      .catch(
        (e: unknown) =>
          on && setError(e instanceof Error ? e.message : String(e)),
      );
    return () => {
      on = false;
    };
  }, [sid, uri, tool, live]);
  useEffect(() => loadPage(), [loadPage]);

  // one host per page: a re-render with an equal call must not start the protocol again
  const host = useMemo(() => {
    if (!page) return null;
    const call = live.current.props.call;
    let last = Number.NEGATIVE_INFINITY;
    const ask = (tool: string, args: Record<string, unknown>) =>
      new Promise<boolean>((answer) => setAsking({ tool, args, answer }));
    const deps: HostDeps = {
      frame: () => frame.current?.contentWindow,
      post: (m) => frame.current?.contentWindow?.postMessage(m, "*"),
      hostInfo: { name: "AnyBot", version: VERSION },
      context: () => ({
        toolInfo: page.tool ? { tool: page.tool } : undefined,
        theme: themeOf(),
        styles: { variables: appStyles() },
        displayMode: live.current.full ? "fullscreen" : "inline",
        availableDisplayModes: ["inline", "fullscreen"],
        containerDimensions: {
          maxHeight: MAX_HEIGHT,
          width: frame.current?.clientWidth ?? 0,
        },
        locale: navigator.language,
        timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone,
        platform: "web",
      }),
      sandbox: {
        csp: page.csp ?? {},
        permissions: buildAllow(page.permissions) ? { clipboardWrite: {} } : {},
      },
      toolInput: call.args,
      toolResult: call.result,
      cancelReason: live.current.props.cancelled,
      callTool: async (name, args) => {
        const tid = live.current.props.threadId ?? undefined;
        const body = { tool: name, arguments: args, thread_id: tid };
        try {
          return await mcpAppApi.call(call.server_id, body);
        } catch (e) {
          if (!(e instanceof ApiError) || e.code !== "mcp_app_confirm") throw e;
          const token = e.params?.approval_token;
          if (!token) throw e;
          if (!(await ask(name, args))) throw new Error("the person said no");
          return mcpAppApi.call(call.server_id, {
            ...body,
            approval_token: token,
          });
        }
      },
      readResource: (uri) => mcpAppApi.read(call.server_id, uri),
      message: (text) => {
        const send = live.current.props.send;
        // only right after the person used the screen, and not in a flood
        if (!send || document.activeElement !== frame.current) return false;
        const now = performance.now();
        if (now - last < SEND_GAP_MS) return false;
        last = now;
        send(text);
        return true;
      },
      openLink: (url) => {
        window.open(url, "_blank", "noopener,noreferrer");
        return true;
      },
      displayMode: (mode: DisplayMode, appModes?: string[]) => {
        const now = live.current.full ? "fullscreen" : "inline";
        if (mode === "pip" || (appModes && !appModes.includes(mode)))
          return now;
        setFull(mode === "fullscreen");
        return mode;
      },
      updateContext: async (p) => {
        const tid = live.current.props.threadId;
        if (!tid) return;
        await mcpAppApi.context(tid, {
          server_id: call.server_id,
          tool: call.tool,
          ...p,
        });
      },
      resize: (h) => {
        if (h !== undefined) setHeight(Math.min(Math.ceil(h), MAX_HEIGHT));
      },
      log: (p) => {
        if (import.meta.env.DEV) console.debug("[mcp app]", p);
      },
    };
    return new AppHost(deps);
  }, [page, live]);

  // before the browser can run the page: its first words come only once
  useLayoutEffect(() => {
    if (!host) return;
    const onMessage = (e: MessageEvent) => host.receive(e.source, e.data);
    window.addEventListener("message", onMessage);
    return () => {
      window.removeEventListener("message", onMessage);
      host.teardown("closed");
    };
  }, [host]);

  useEffect(() => {
    if (theme === undefined) return;
    host?.contextChanged({
      theme: themeOf(),
      styles: { variables: appStyles() },
    });
  }, [host, theme]);

  useEffect(() => {
    host?.contextChanged({
      displayMode: full ? "fullscreen" : "inline",
      containerDimensions: full
        ? {
            height: frame.current?.clientHeight ?? 0,
            width: frame.current?.clientWidth ?? 0,
          }
        : { maxHeight: MAX_HEIGHT, width: frame.current?.clientWidth ?? 0 },
    });
  }, [host, full]);

  const srcdoc = useMemo(
    () => (page ? withCsp(page.html, buildCsp(page.csp)) : ""),
    [page],
  );
  const label = t("mcpApp.title", { server: call.server, tool: call.tool });
  return (
    <div className="md mcp-app">
      <DiagramFrame
        kind="mcp-app"
        code=""
        lang="html"
        label={label}
        noSource
        full={full}
        onFull={setFull}
      >
        {() =>
          page ? (
            <iframe
              ref={frame}
              className="mcp-app-frame"
              title={label}
              sandbox="allow-scripts"
              allow={buildAllow(page.permissions)}
              srcDoc={srcdoc}
              style={!full && height > 0 ? { height } : undefined}
            />
          ) : error ? (
            <ErrorNote
              text={t("mcpApp.failed", { why: error })}
              retry={() => void loadPage()}
            />
          ) : (
            <Skeleton rows={2} />
          )
        }
      </DiagramFrame>
      {asking ? (
        <Dialog
          title={t("mcpApp.confirmTitle", { tool: asking.tool })}
          onClose={() => {
            asking.answer(false);
            setAsking(null);
          }}
          confirm={{
            label: t("mcpApp.allowOnce"),
            onClick: () => {
              asking.answer(true);
              setAsking(null);
            },
          }}
        >
          <p>{t("mcpApp.confirmBody", { server: call.server })}</p>
          <pre className="mcp-app-args">
            {JSON.stringify(asking.args, null, 2)}
          </pre>
        </Dialog>
      ) : null}
    </div>
  );
}
