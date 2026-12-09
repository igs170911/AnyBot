import type { StepLine } from "../../lib/chatTypes";
import { useWidgetActions } from "../../ui/markdown/widget/WidgetActions";
import { type McpAppCall, McpAppFrame } from "../../ui/mcpApp/McpAppFrame";

/** One call of a tool with a screen in a reply: what it left, and why it has no result if it has none. */
type Shown = { id: string; call: McpAppCall; cancelled?: string };

/** The calls of tools with a screen (MCP Apps) a turn made, once they ended. */
export function appCalls(steps: StepLine[] | undefined): Shown[] {
  const out: Shown[] = [];
  for (const s of steps ?? []) {
    const d = s.detail;
    if (d?.kind !== "mcp_app" || s.state === "running" || s.state === "waiting")
      continue;
    const cancelled = d.result ? undefined : (s.result ?? s.state);
    out.push({ id: s.id, call: d, cancelled });
  }
  return out;
}

/** The screens of the MCP App tools a reply called, under its answer; the person can use them there. */
export function McpAppCards(props: {
  steps: StepLine[] | undefined;
  threadId?: number | null;
}) {
  const actions = useWidgetActions();
  const shown = appCalls(props.steps);
  if (shown.length === 0) return null;
  return (
    <>
      {shown.map((s) => (
        <McpAppFrame
          key={s.id}
          call={s.call}
          cancelled={s.cancelled}
          threadId={props.threadId}
          send={actions?.send}
        />
      ))}
    </>
  );
}
