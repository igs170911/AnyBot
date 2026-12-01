import {
  Activity,
  Brain,
  FileOutput,
  Plus,
  Settings,
  Workflow,
} from "lucide-react";
import { type ComponentType, type ReactNode, useState } from "react";
import type { Bot, Group } from "../../lib/api";
import { go } from "../../lib/router";
import { BotGroups } from "./BotGroups";
import type { NewGroup } from "./BotMenu";
import { PinnedCell } from "./BotRow";
import { GroupNameDialog } from "./GroupNameDialog";
import { usePopover } from "./usePopover";
import "./shell.css";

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

function AddMenu({ newGroup }: { newGroup: NewGroup }) {
  const pop = usePopover();
  return (
    <div ref={pop.ref} className="add-menu">
      <button
        type="button"
        className="icon-btn"
        aria-label="新增"
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
      >
        <Plus size={18} />
      </button>
      {pop.open ? (
        <div className="rail-pop" style={pop.style} role="menu">
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              pop.setOpen(false);
              go("#/manage/bot/new");
            }}
          >
            新增 Bot
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              pop.setOpen(false);
              newGroup(() => {});
            }}
          >
            新增分區
          </button>
        </div>
      ) : null}
    </div>
  );
}

export function Rail(props: {
  search?: ReactNode;
  threads?: ReactNode;
  view: string;
  bots: Bot[];
  groups: Group[];
  current?: number;
  changed: () => void;
  open: boolean;
  close: () => void;
}) {
  const { bots, groups, current, changed, open, close } = props;
  const [naming, setNaming] = useState<((g: Group) => void) | null>(null);
  const newGroup: NewGroup = (then) => setNaming(() => then);
  const pinned = bots.filter((b) => b.pinned);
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
        <div className="rail-tools">
          {props.search}
          <AddMenu newGroup={newGroup} />
        </div>
        {bots.length === 0 ? (
          <p className="sub rail-empty">還沒有 Bot</p>
        ) : (
          <ul className="pinned-grid">
            {pinned.map((b) => (
              <PinnedCell
                key={b.id}
                bot={b}
                groups={groups}
                changed={changed}
                newGroup={newGroup}
                current={current}
              />
            ))}
          </ul>
        )}
        {props.threads}
        <BotGroups
          bots={bots}
          groups={groups}
          current={current}
          changed={changed}
          newGroup={newGroup}
        />
        <div className="rail-bottom">
          <ul className="entries">
            {VIEWS.map(({ id, label, Icon }) => (
              <li key={id}>
                <a
                  href={`#/${id}`}
                  className={props.view === id ? "on" : ""}
                  onClick={close}
                >
                  <Icon size={18} />
                  {label}
                </a>
              </li>
            ))}
          </ul>
          <div className="rail-foot">
            <span className="me">
              <i className="me-dot" aria-hidden="true">
                你
              </i>
              你
            </span>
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
          </div>
        </div>
      </nav>
      {naming ? (
        <GroupNameDialog
          close={() => setNaming(null)}
          made={(g) => {
            const then = naming;
            setNaming(null);
            changed();
            then(g);
          }}
        />
      ) : null}
    </>
  );
}
