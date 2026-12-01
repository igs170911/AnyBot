import { Activity, Brain, FileOutput, Settings, Workflow } from "lucide-react";
import { type ComponentType, useEffect, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { api, type Bot } from "../../lib/api";
import { go } from "../../lib/router";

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

function PinnedBots() {
  const [bots, setBots] = useState<Bot[] | null>(null);
  useEffect(() => {
    api
      .bots()
      .then(setBots)
      .catch(() => setBots([]));
  }, []);
  const pinned = bots?.filter((b) => b.pinned) ?? [];
  return (
    <div className="pinned">
      {pinned.length === 0 ? (
        <span className="sub">還沒有 Bot</span>
      ) : (
        <ul className="pinned-grid">
          {pinned.map((b) => (
            <li key={b.id}>
              <a
                href={`#/manage/bot/${b.id}`}
                title={b.name}
                aria-label={b.name}
              >
                <BotFace face={b.face} scale={3} />
                <span className="name">{b.name}</span>
              </a>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export function Rail({
  view,
  open,
  close,
}: {
  view: string;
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
        <PinnedBots />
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
