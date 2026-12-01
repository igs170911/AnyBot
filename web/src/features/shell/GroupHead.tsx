import { ChevronDown, ChevronRight, MoreHorizontal } from "lucide-react";
import { useState } from "react";
import { api, type Group } from "../../lib/api";
import { usePopover } from "./usePopover";

/** The small title of a section: click folds it; the "..." menu manages it. */
export function GroupHead({
  group,
  count,
  collapsed,
  toggle,
  first,
  last,
  changed,
}: {
  group: Group;
  count: number;
  collapsed: boolean;
  toggle: () => void;
  first: boolean;
  last: boolean;
  changed: () => void;
}) {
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
      setProblem(e instanceof Error ? e.message : "沒有成功");
      return false;
    }
  };
  const commit = async () => {
    const name = draft.trim();
    if (name === "" || name === group.name) return setEditing(false);
    if (await run(() => api.renameGroup(group.id, name))) setEditing(false);
  };
  const item = (label: string, f: () => void, disabled = false) => (
    <button
      type="button"
      role="menuitem"
      disabled={disabled}
      onClick={() => {
        pop.setOpen(false);
        f();
      }}
    >
      {label}
    </button>
  );
  return (
    <div ref={pop.ref} className="group-head">
      {editing ? (
        <input
          className="group-edit"
          aria-label="分區名稱"
          value={draft}
          maxLength={20}
          ref={(el) => el?.focus()}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={() => void commit()}
          onKeyDown={(e) => {
            if (e.key === "Enter") void commit();
            if (e.key === "Escape") setEditing(false);
          }}
        />
      ) : (
        <button
          type="button"
          className="group-toggle"
          aria-expanded={!collapsed}
          title="雙擊改名"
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
          <span className="sub">{count}</span>
        </button>
      )}
      <button
        type="button"
        className="more-btn"
        aria-label={`分區選項 ${group.name}`}
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
      >
        <MoreHorizontal size={15} />
      </button>
      {pop.open ? (
        <div
          className="rail-pop"
          style={pop.style}
          role="menu"
          aria-label="分區操作"
        >
          {item("重新命名", () => {
            setDraft(group.name);
            setEditing(true);
          })}
          {item(
            "上移",
            () => void run(() => api.moveGroup(group.id, "up")),
            first,
          )}
          {item(
            "下移",
            () => void run(() => api.moveGroup(group.id, "down")),
            last,
          )}
          <button
            type="button"
            role="menuitem"
            className="danger"
            onClick={() => {
              pop.setOpen(false);
              setConfirm(true);
            }}
          >
            刪除
          </button>
        </div>
      ) : null}
      {problem ? <p className="error">{problem}</p> : null}
      {confirm ? (
        <div className="overlay">
          <div className="dialog" role="dialog" aria-label="刪除分區">
            <h2>刪除分區「{group.name}」？</h2>
            <p className="sub">裡面的 Bot 會回到沒有分區。</p>
            <div className="actions">
              <button
                type="button"
                className="btn"
                onClick={() => setConfirm(false)}
              >
                取消
              </button>
              <button
                type="button"
                className="btn primary"
                onClick={() => {
                  setConfirm(false);
                  void run(() => api.deleteGroup(group.id));
                }}
              >
                刪除
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
