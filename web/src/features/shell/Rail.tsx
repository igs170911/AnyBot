import { Activity, Brain, FileOutput, Settings, Workflow } from "lucide-react";
import type { ComponentType } from "react";
import { PixelBot } from "../../avatar/PixelBot";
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
        <div className="pinned">
          <PixelBot shape="blob" color="#c06244" state="idle" scale={4} />
          <span className="sub">還沒有 Bot</span>
        </div>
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
