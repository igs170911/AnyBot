import {
  Bug,
  ClipboardList,
  LayoutDashboard,
  ListTodo,
  type LucideIcon,
  NotebookText,
  SquareKanban,
  Table,
} from "lucide-react";
import type { McpServer } from "../../../lib/api";

/** An app that is connected with one press. */
export type McpApp = {
  /** The name of its connection, and the key of its line in `mcp.app.*`. */
  key:
    | "notion"
    | "todoist"
    | "atlassian"
    | "linear"
    | "airtable"
    | "miro"
    | "sentry";
  label: string;
  url: string;
  icon: LucideIcon;
};

/**
 * Apps whose own documents (read 2026-12-24) let any program sign in by itself, with no
 * developer account and no key to copy. Left out: GitHub, Google, Figma, Canva and Asana want a
 * registered program, and monday.com an administrator's yes.
 */
export const APPS: McpApp[] = [
  {
    key: "notion",
    label: "Notion",
    url: "https://mcp.notion.com/mcp",
    icon: NotebookText,
  },
  {
    key: "todoist",
    label: "Todoist",
    url: "https://ai.todoist.net/mcp",
    icon: ListTodo,
  },
  {
    key: "atlassian",
    label: "Jira / Confluence",
    url: "https://mcp.atlassian.com/v2/mcp",
    icon: ClipboardList,
  },
  {
    key: "linear",
    label: "Linear",
    url: "https://mcp.linear.app/mcp",
    icon: SquareKanban,
  },
  {
    key: "airtable",
    label: "Airtable",
    url: "https://mcp.airtable.com/mcp",
    icon: Table,
  },
  {
    key: "miro",
    label: "Miro",
    url: "https://mcp.miro.com/",
    icon: LayoutDashboard,
  },
  {
    key: "sentry",
    label: "Sentry",
    url: "https://mcp.sentry.dev/mcp",
    icon: Bug,
  },
];

/** The app a connection is of, if it is one of the list. */
export function appOf(s: Pick<McpServer, "url">): McpApp | undefined {
  return APPS.find((a) => a.url === s.url);
}
