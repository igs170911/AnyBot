import { Activity, Brain, FileOutput, Settings, Workflow } from "lucide-react";
import type { ComponentType, ReactNode } from "react";
import { BotFace } from "../../avatar/BotFace";
import type { Bot } from "../../lib/api";
import { go } from "../../lib/router";
import { BotList, UnpinButton } from "./BotList";

export const VIEWS: {
  id: string;
  label: string;
  Icon: ComponentType<{ size?: number }>;
}[] = [
  { id: "memory", label: "記憶", Icon: Brain },
  { id: "outputs", label: "產出", Icon: FileOutput },
  { id: "automation", label: "自動化", Icon: Workflow },
  { id: "activity", label: "活動", Icon: Activity },
];

function PinnedBots(props: {
  bots: Bot[];
  current?: number;
  changed: () => void;
}) {
  const { bots, current, changed } = props;
  const pinned = bots.filter((b) => b.pinned);
  if (pinned.length === 0) {
    return bots.length === 0 ? (
      <div className="pinned">
        <span className="sub">還沒有 Bot</span>
      </div>
    ) : null;
  }
  return (
    <div className="pinned">
      <ul className="pinned-grid">
        {pinned.map((b) => (
          <li key={b.id}>
            <UnpinButton bot={b} changed={changed} />
            <a
              href={`#/chat/${b.id}`}
              title={b.name}
              aria-label={b.name}
              aria-current={b.id === current ? "page" : undefined}
            >
              <BotFace face={b.face} scale={3} />
              <span className="name">{b.name}</span>
            </a>
          </li>
        ))}
      </ul>
    </div>
  );
}

export function Rail({
  view,
  bots,
  current,
  changed,
  open,
  close,
  search,
  threads,
}: {
  search?: ReactNode;
  threads?: ReactNode;
  view: string;
  bots: Bot[];
  current?: number;
  changed: () => void;
  open: boolean;
  close: () => void;
}) {
  return (
    <>
      {open && (
        <button
          type="button"
          className="scrim"
          aria-label="關閉選單"
          onClick={close}
        />
      )}
      <nav className={`rail${open ? " open" : ""}`} aria-label="側邊欄">
        {search}
        <PinnedBots bots={bots} current={current} changed={changed} />
        <BotList
          bots={bots.filter((b) => !b.pinned)}
          current={current}
          changed={changed}
        />
        {threads}
        <ul className="entries">
          {VIEWS.map(({ id, label, Icon }) => (
            <li key={id}>
              <a
                href={`#/${id}`}
                className={view === id ? "on" : ""}
                onClick={close}
              >
                <Icon size={18} />
                {label}
              </a>
            </li>
          ))}
        </ul>
        <button
          type="button"
          className="manage-link"
          onClick={() => {
            close();
            go("#/manage/bot");
          }}
        >
          <Settings size={18} />
          管理
        </button>
      </nav>
    </>
  );
}
