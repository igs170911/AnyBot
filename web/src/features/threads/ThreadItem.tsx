import { ArchiveRestore, MessageSquare, MoreHorizontal } from "lucide-react";
import { type RefObject, useEffect, useRef, useState } from "react";
import type { ChatThread } from "../../lib/api";
import { usePlacement } from "../../ui/usePlacement";
import { statusOf, titleOf } from "./threadState";

export type ThreadActions = {
  rename: (t: ChatThread, title: string) => void;
  archive: (t: ChatThread) => void;
  restore: (t: ChatThread) => void;
  remove: (t: ChatThread) => void;
};

function Status({ t, current }: { t: ChatThread; current: boolean }) {
  const s = statusOf(t, current, Date.now());
  switch (s.kind) {
    case "running":
      return <span className="dot run" role="img" aria-label="進行中" />;
    case "queued":
      return <span className="thread-tag">排隊中</span>;
    case "waiting":
      return <span className="thread-tag amber">等你</span>;
    case "unread":
      return <span className="dot unread" role="img" aria-label="有新回覆" />;
    case "age":
      return <span className="thread-age">{s.label}</span>;
  }
}

export function ThreadPop(props: {
  t: ChatThread;
  actions: ThreadActions;
  edit: () => void;
  close: () => void;
  /** The row (or button) the menu hangs from. */
  anchor: RefObject<HTMLElement | null>;
}) {
  const { t, actions, edit, close, anchor } = props;
  const ref = usePlacement<HTMLDivElement>(true, anchor, { align: "end" });
  // Close on Escape or a click outside the row (or header) that owns the menu.
  useEffect(() => {
    const owner = anchor.current;
    const away = (e: MouseEvent) => {
      if (!owner?.contains(e.target as Node)) close();
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [close, anchor]);
  const busy = t.state !== "idle";
  const run = (f: () => void) => () => {
    close();
    f();
  };
  return (
    <div className="thread-pop" role="menu" ref={ref}>
      <button type="button" role="menuitem" onClick={run(edit)}>
        改名
      </button>
      <button
        type="button"
        role="menuitem"
        disabled={busy}
        title={busy ? "對話進行中，不能封存" : undefined}
        onClick={run(() => actions.archive(t))}
      >
        封存
      </button>
      {busy ? <p className="sub hint">進行中的對話不能封存</p> : null}
      <button
        type="button"
        role="menuitem"
        className="danger"
        onClick={run(() => actions.remove(t))}
      >
        刪除
      </button>
    </div>
  );
}

export function ThreadItem(props: {
  t: ChatThread;
  current: boolean;
  /** The row the arrow keys are on. */
  kb?: boolean;
  archived: boolean;
  actions: ThreadActions;
  href: string;
  go: () => void;
}) {
  const { t, current, archived, actions } = props;
  const [menu, setMenu] = useState(false);
  const row = useRef<HTMLLIElement>(null);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const commit = () => {
    setEditing(false);
    if (draft.trim() !== (t.title_custom ?? "")) actions.rename(t, draft);
  };
  return (
    <li
      ref={row}
      className={`thread-row${current ? " current" : ""}${props.kb ? " kb" : ""}`}
    >
      {editing ? (
        <input
          className="thread-edit"
          aria-label="對話名稱"
          value={draft}
          maxLength={40}
          ref={(el) => el?.focus()}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter") commit();
            if (e.key === "Escape") setEditing(false);
          }}
        />
      ) : (
        <a
          href={props.href}
          onClick={props.go}
          aria-current={current ? "page" : undefined}
        >
          <MessageSquare size={15} className="thread-ico" aria-hidden="true" />
          <span className="thread-title">{titleOf(t)}</span>
        </a>
      )}
      {!editing && <Status t={t} current={current} />}
      {archived ? (
        <button
          type="button"
          className="thread-more"
          aria-label="還原"
          title="還原"
          onClick={() => actions.restore(t)}
        >
          <ArchiveRestore size={15} />
        </button>
      ) : (
        <button
          type="button"
          className="thread-more"
          aria-label="對話選項"
          aria-expanded={menu}
          onClick={() => {
            setDraft(t.title_custom ?? t.title);
            setMenu(!menu);
          }}
        >
          <MoreHorizontal size={15} />
        </button>
      )}
      {menu ? (
        <ThreadPop
          t={t}
          anchor={row}
          actions={actions}
          edit={() => setEditing(true)}
          close={() => setMenu(false)}
        />
      ) : null}
    </li>
  );
}
