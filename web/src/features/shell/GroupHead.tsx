import {
  ArrowDown,
  ArrowUp,
  ChevronDown,
  ChevronRight,
  type LucideIcon,
  MoreHorizontal,
  Pencil,
  Trash2,
} from "lucide-react";
import { useState } from "react";
import { useT } from "../../i18n";
import { api, type Group } from "../../lib/api";
import { isEnter } from "../../lib/ime";
import { Button } from "../../ui/Button";
import { MENU, MenuItem, MenuSep } from "../../ui/Menu";
import { RowButton } from "../../ui/RowButton";
import { TextField } from "../../ui/TextField";
import { usePopover } from "../../ui/usePopover";

/** The small title of a section: click folds it; the "..." menu manages it. */
export function GroupHead({
  group,
  collapsed,
  toggle,
  first,
  last,
  changed,
}: {
  group: Group;
  collapsed: boolean;
  toggle: () => void;
  first: boolean;
  last: boolean;
  changed: () => void;
}) {
  const t = useT();
  const pop = usePopover();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(group.name);
  const [confirm, setConfirm] = useState(false);
  const [problem, setProblem] = useState("");
  const run = async (f: () => Promise<unknown>) => {
    setProblem("");
    try {
      await f();
      changed();
      return true;
    } catch (e) {
      setProblem(e instanceof Error ? e.message : t("shell.failed"));
      return false;
    }
  };
  const commit = async () => {
    const name = draft.trim();
    if (name === "" || name === group.name) return setEditing(false);
    if (await run(() => api.renameGroup(group.id, name))) setEditing(false);
  };
  const item = (
    icon: LucideIcon,
    label: string,
    f: () => void,
    disabled = false,
  ) => (
    <MenuItem
      icon={icon}
      label={label}
      disabled={disabled}
      onSelect={() => {
        pop.setOpen(false);
        f();
      }}
    />
  );
  return (
    <div ref={pop.ref} className="group-head">
      {editing ? (
        <TextField
          className="group-edit"
          aria-label={t("shell.group.name")}
          value={draft}
          maxLength={20}
          ref={(el) => el?.focus()}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={() => void commit()}
          onKeyDown={(e) => {
            if (isEnter(e)) void commit();
            if (e.key === "Escape") setEditing(false);
          }}
        />
      ) : (
        <RowButton
          className="group-toggle"
          aria-expanded={!collapsed}
          title={t("shell.group.renameHint")}
          onContextMenu={(e) => {
            e.preventDefault();
            pop.setOpen(true);
          }}
          onClick={(e) => {
            if (e.detail === 1) toggle();
          }}
          onDoubleClick={() => {
            toggle();
            setDraft(group.name);
            setEditing(true);
          }}
        >
          {collapsed ? <ChevronRight size={14} /> : <ChevronDown size={14} />}
          {group.name}
        </RowButton>
      )}
      <RowButton
        className="more-btn"
        aria-label={t("shell.group.options", { name: group.name })}
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
      >
        <MoreHorizontal size={15} />
      </RowButton>
      {pop.open ? (
        <div
          className={MENU}
          ref={pop.popRef}
          role="menu"
          aria-label={t("shell.group.actions")}
        >
          {item(Pencil, t("shell.group.rename"), () => {
            setDraft(group.name);
            setEditing(true);
          })}
          <MenuSep />
          {item(
            ArrowUp,
            t("shell.group.up"),
            () => void run(() => api.moveGroup(group.id, "up")),
            first,
          )}
          {item(
            ArrowDown,
            t("shell.group.down"),
            () => void run(() => api.moveGroup(group.id, "down")),
            last,
          )}
          <MenuSep />
          <MenuItem
            icon={Trash2}
            label={t("shell.group.delete")}
            danger
            onSelect={() => {
              pop.setOpen(false);
              setConfirm(true);
            }}
          />
        </div>
      ) : null}
      {problem ? <p className="error">{problem}</p> : null}
      {confirm ? (
        <div className="overlay">
          <div
            className="dialog"
            role="dialog"
            aria-label={t("shell.group.deleteLabel")}
          >
            <h2>{t("shell.group.deleteTitle", { name: group.name })}</h2>
            <p className="sub">{t("shell.group.deleteBody")}</p>
            <div className="actions">
              <Button onClick={() => setConfirm(false)}>
                {t("shell.group.cancel")}
              </Button>
              <Button
                onClick={() => {
                  setConfirm(false);
                  void run(() => api.deleteGroup(group.id));
                }}
                variant="primary"
              >
                {t("shell.group.delete")}
              </Button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
