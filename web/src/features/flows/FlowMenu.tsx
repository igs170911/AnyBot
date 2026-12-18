import {
  ChevronDown,
  Copy,
  FilePlus,
  History,
  List,
  Pencil,
  Trash2,
  Workflow,
} from "lucide-react";
import { useT } from "../../i18n";
import type { Flow } from "../../lib/api/flows";
import { MENU, MenuItem, MenuSep } from "../../ui/Menu";
import { RowButton } from "../../ui/RowButton";
import { usePopover } from "../../ui/usePopover";
import { stepCountOf } from "./flowSummary";

export type MenuAction = "new" | "versions" | "rename" | "copy" | "delete";

/** Cap quick-switch entries so hundreds of workflows do not overflow the menu. */
const QUICK_MAX = 15;

/**
 * Top left: the workflow's name; it opens the menu of recent workflows (with
 * step counts), link back to the full overview when capped, and 新建、版本歷史、
 * 改名、副本、刪除 (FR-wf-1).
 */
export function FlowMenu({
  flow,
  flows,
  open: openFlow,
  openAll,
  act,
}: {
  flow: Flow | null;
  flows: Flow[];
  open: (id: number) => void;
  openAll?: () => void;
  act: (a: MenuAction) => void;
}) {
  const t = useT();
  const pop = usePopover<HTMLDivElement>({ align: "start" });
  const pick = (f: () => void) => () => {
    pop.setOpen(false);
    f();
  };
  const visible = flows.slice(0, QUICK_MAX);
  return (
    <div ref={pop.ref} className="fl-name">
      <RowButton
        className="fl-name-btn"
        aria-haspopup="menu"
        aria-expanded={pop.open}
        aria-label={t("flows.menu")}
        onClick={() => pop.setOpen(!pop.open)}
      >
        <Workflow size={20} aria-hidden="true" />
        <span>{flow?.name ?? t("flows.title")}</span>
        <ChevronDown size={16} aria-hidden="true" />
      </RowButton>
      {pop.open ? (
        <div className={MENU} ref={pop.popRef} role="menu">
          {visible.map((f) => (
            <MenuItem
              key={f.id}
              icon={Workflow}
              label={f.name}
              end={t("flows.steps", { n: stepCountOf(f) })}
              onSelect={pick(() => openFlow(f.id))}
            />
          ))}
          {openAll && flows.length > QUICK_MAX ? (
            <MenuItem
              icon={List}
              label={t("flows.overview.allFlowsMenu", { n: flows.length })}
              onSelect={pick(openAll)}
            />
          ) : null}
          {flows.length ? <MenuSep /> : null}
          <MenuItem
            icon={FilePlus}
            label={t("flows.new")}
            onSelect={pick(() => act("new"))}
          />
          {flow ? (
            <>
              <MenuItem
                icon={History}
                label={t("flows.versions")}
                onSelect={pick(() => act("versions"))}
              />
              <MenuItem
                icon={Pencil}
                label={t("flows.rename")}
                onSelect={pick(() => act("rename"))}
              />
              <MenuItem
                icon={Copy}
                label={t("flows.copy")}
                onSelect={pick(() => act("copy"))}
              />
              <MenuSep />
              <MenuItem
                icon={Trash2}
                label={t("flows.delete")}
                danger
                onSelect={pick(() => act("delete"))}
              />
            </>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
