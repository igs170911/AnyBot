import {
  Archive,
  ArchiveRestore,
  FolderOpen,
  LayoutTemplate,
  MessageSquare,
  MoreHorizontal,
  Pencil,
  Trash2,
} from "lucide-react";
import { type RefObject, useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import type { ChatThread } from "../../lib/api";
import { isEnter, isEscape } from "../../lib/ime";
import { MENU, MenuItem, MenuNote, MenuSep } from "../../ui/Menu";
import { RowButton } from "../../ui/RowButton";
import { TextField } from "../../ui/TextField";
import { usePlacement } from "../../ui/usePlacement";
import { statusOf, titleOf } from "./threadState";

export type ThreadActions = {
  rename: (t: ChatThread, title: string) => void;
  archive: (t: ChatThread) => void;
  restore: (t: ChatThread) => void;
  remove: (t: ChatThread) => void;
};

function Status({ t: th, current }: { t: ChatThread; current: boolean }) {
  const t = useT();
  const s = statusOf(th, current, Date.now());
  switch (s.kind) {
    case "running":
      return (
        <span
          className="dot run"
          role="img"
          aria-label={t("threads.status.running")}
        />
      );
    case "queued":
      return <span className="thread-tag">{t("threads.status.queued")}</span>;
    case "waiting":
      return (
        <span className="thread-tag amber">{t("threads.status.waiting")}</span>
      );
    case "failed":
      return (
        <span className="thread-tag red">{t("threads.status.failed")}</span>
      );
    case "unread":
      return (
        <span
          className="dot unread"
          role="img"
          aria-label={t("threads.status.unread")}
        />
      );
    case "age":
      return <span className="thread-age">{s.label}</span>;
  }
}

export function ThreadPop(props: {
  t: ChatThread;
  actions: ThreadActions;
  edit: () => void;
  /** Opens the drawer of this conversation's files (the chat header's menu only). */
  files?: () => void;
  /** Opens the drawer of the Bot's pages (the chat header's menu only). */
  pages?: () => void;
  close: () => void;
  /** The row (or button) the menu hangs from. */
  anchor: RefObject<HTMLElement | null>;
}) {
  const t = useT();
  const { t: th, actions, edit, files, pages, close, anchor } = props;
  const ref = usePlacement<HTMLDivElement>(true, anchor, { align: "end" });
  // Close on Escape or a click outside the row (or header) that owns the menu.
  useEffect(() => {
    const owner = anchor.current;
    const away = (e: MouseEvent) => {
      if (!owner?.contains(e.target as Node)) close();
    };
    const esc = (e: KeyboardEvent) => {
      if (isEscape(e)) close();
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [close, anchor]);
  const busy = th.state !== "idle";
  const run = (f: () => void) => () => {
    close();
    f();
  };
  return (
    <div className={`thread-pop ${MENU}`} role="menu" ref={ref}>
      <MenuItem
        icon={Pencil}
        label={t("threads.item.rename")}
        onSelect={run(edit)}
      />
      {files ? (
        <MenuItem
          icon={FolderOpen}
          label={t("threads.item.files")}
          onSelect={run(files)}
        />
      ) : null}
      {pages ? (
        <MenuItem
          icon={LayoutTemplate}
          label={t("pages.openDrawer")}
          onSelect={run(pages)}
        />
      ) : null}
      <MenuItem
        icon={Archive}
        label={t("threads.item.archive")}
        disabled={busy}
        title={busy ? t("threads.item.busyTitle") : undefined}
        onSelect={run(() => actions.archive(th))}
      />
      {busy ? (
        <MenuNote className="hint wrap">{t("threads.item.busyHint")}</MenuNote>
      ) : null}
      <MenuSep />
      <MenuItem
        icon={Trash2}
        label={t("threads.deleteBtn")}
        danger
        onSelect={run(() => actions.remove(th))}
      />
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
  const t = useT();
  const { t: th, current, archived, actions } = props;
  const [menu, setMenu] = useState(false);
  const row = useRef<HTMLLIElement>(null);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const commit = () => {
    setEditing(false);
    if (draft.trim() !== (th.title_custom ?? "")) actions.rename(th, draft);
  };
  return (
    <li
      ref={row}
      className={`thread-row${current ? " current" : ""}${props.kb ? " kb" : ""}`}
    >
      {editing ? (
        <TextField
          className="thread-edit"
          aria-label={t("threads.item.name")}
          value={draft}
          maxLength={40}
          ref={(el) => el?.focus()}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (isEnter(e)) commit();
            if (isEscape(e)) setEditing(false);
          }}
        />
      ) : (
        <a
          href={props.href}
          onClick={props.go}
          aria-current={current ? "page" : undefined}
        >
          <MessageSquare size={15} className="thread-ico" aria-hidden="true" />
          <span className="thread-title">{titleOf(th)}</span>
        </a>
      )}
      {!editing && <Status t={th} current={current} />}
      {archived ? (
        <RowButton
          className="thread-more"
          aria-label={t("threads.item.restore")}
          title={t("threads.item.restore")}
          onClick={() => actions.restore(th)}
        >
          <ArchiveRestore size={15} />
        </RowButton>
      ) : (
        <RowButton
          className="thread-more"
          aria-label={t("threads.item.options")}
          aria-expanded={menu}
          onClick={() => {
            setDraft(th.title_custom ?? th.title);
            setMenu(!menu);
          }}
        >
          <MoreHorizontal size={15} />
        </RowButton>
      )}
      {menu ? (
        <ThreadPop
          t={th}
          anchor={row}
          actions={actions}
          edit={() => setEditing(true)}
          close={() => setMenu(false)}
        />
      ) : null}
    </li>
  );
}
