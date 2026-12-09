import { t, useT } from "../../../i18n";
import type { McpTool } from "../../../lib/api";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { ErrorNote } from "../../../ui/ErrorNote";
import { Tag } from "../../../ui/Tag";

/** The tool name without the `mcp__server__` the Bots see. */
export function shortName(server: string, name: string): string {
  const prefix = `mcp__${server}__`;
  return name.startsWith(prefix) ? name.slice(prefix.length) : name;
}

/** What a test of a connection came to: the tools it offers, or why it failed. */
export type McpResult = { tools: McpTool[] } | { error: string };

/** The result of testing one server: each tool with its description, a read-only one tagged. */
export function McpTools({
  name,
  result,
  onClose,
}: {
  name: string;
  result: McpResult;
  onClose: () => void;
}) {
  useT();
  return (
    <Dialog
      title={t("mcp.toolsOf", { name })}
      onClose={onClose}
      footer={<Button onClick={onClose}>{t("common.close")}</Button>}
    >
      {"error" in result ? (
        <ErrorNote text={t("mcp.testFailed", { reason: result.error })} />
      ) : result.tools.length === 0 ? (
        <p className="sub">{t("mcp.noTools")}</p>
      ) : (
        <ul className="mcp-tools">
          {result.tools.map((tool) => (
            <li key={tool.name}>
              <span className="mcp-tool-name">
                <b className="mono">{shortName(name, tool.name)}</b>
                {tool.read_only ? <Tag>{t("mcp.readOnly")}</Tag> : null}
              </span>
              {tool.description ? (
                <span className="sub">{tool.description}</span>
              ) : null}
            </li>
          ))}
        </ul>
      )}
    </Dialog>
  );
}
