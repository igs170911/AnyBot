import {
  Bot,
  Brain,
  Calendar,
  ChartColumn,
  CodeXml,
  Cpu,
  FolderOpen,
  HardDrive,
  Inbox,
  ListChecks,
  Lock,
  type LucideIcon,
  Puzzle,
  SlidersHorizontal,
  Workflow,
} from "lucide-react";
import type { Key } from "../i18n";

/** A page one can go to: what it is called, its picture, and where it is. */
export type Place = {
  id: string;
  label: Key;
  Icon: LucideIcon;
  href: string;
  /** The other views it covers. */
  also?: string[];
};

const MEMORY: Place = {
  id: "memory",
  label: "shell.views.memory",
  Icon: Brain,
  href: "#/memory",
};
const FILES: Place = {
  id: "outputs",
  label: "shell.views.outputs",
  Icon: FolderOpen,
  href: "#/outputs",
};

const CODE: Place = {
  id: "code",
  label: "shell.views.code",
  Icon: CodeXml,
  href: "#/code",
};

/** The entries at the bottom of the rail. 日程 is the first tab of 自動化 (wiki 19 ui-v9-auto-cal). */
export const RAIL_PLACES: Place[] = [
  CODE,
  MEMORY,
  FILES,
  {
    id: "automation",
    label: "shell.views.automation",
    Icon: Workflow,
    href: "#/schedule",
    also: ["schedule"],
  },
];

/**
 * Every page that is not a chat and not 管理, each under its own name: what a phone's 「更多」 and
 * Ctrl+K list. 互動頁面 is left out: pages belong to a Bot and open from its chat (user, 12-13).
 */
export const PAGES: Place[] = [
  { id: "now", label: "now.title", Icon: Inbox, href: "#/now" },
  CODE,
  FILES,
  MEMORY,
  {
    id: "schedule",
    label: "schedule.tabs.schedule",
    Icon: Calendar,
    href: "#/schedule",
  },
  {
    id: "automation",
    label: "schedule.tabs.flows",
    Icon: Workflow,
    href: "#/automation",
  },
  {
    id: "activity",
    label: "shell.views.activity",
    Icon: ListChecks,
    href: "#/activity",
  },
  {
    id: "usage",
    label: "tasks.tabs.usage",
    Icon: ChartColumn,
    href: "#/usage",
  },
];

const manage = (id: string, label: Key, Icon: LucideIcon): Place => ({
  id,
  label,
  Icon,
  href: `#/manage/${id}`,
});

/** The sections of 管理. */
export const MANAGE_PLACES: Place[] = [
  manage("bot", "manage.bot", Bot),
  manage("models", "manage.models", Cpu),
  manage("skills", "manage.skills", Puzzle),
  manage("machines", "manage.machines", HardDrive),
  manage("security", "manage.security", Lock),
  manage("system", "manage.system", SlidersHorizontal),
];
