import {
  Activity,
  Brain,
  FileOutput,
  Plus,
  Settings,
  Workflow,
} from "lucide-react";
import { type ComponentType, type ReactNode, useState } from "react";
import { api, type Bot, type Group } from "../../lib/api";
import { useInstall } from "../../lib/install";
import { go } from "../../lib/router";
import { InstallCard } from "../pwa/InstallCard";
import { InstallDialog } from "../pwa/InstallDialog";
import { BotGroups } from "./BotGroups";
import type { NewGroup } from "./BotMenu";
import { PinnedCell } from "./BotRow";
import { GroupNameDialog } from "./GroupNameDialog";
import type { Answering } from "./useAnswering";
import { usePopover } from "./usePopover";
import { YouMenu } from "./YouMenu";
import "./shell.css";

export const VIEWS: {
  id: string;
  label: string;
  Icon: ComponentType<{ size?: number }>;
  /** Shown in the rail only once the feature exists; the routes stay. */
  ready: boolean;
}[] = [
  { id: "memory", label: "記憶", Icon: Brain, ready: false },
  { id: "outputs", label: "產出", Icon: FileOutput, ready: false },
  { id: "automation", label: "自動化", Icon: Workflow, ready: false },
  { id: "activity", label: "活動", Icon: Activity, ready: false },
];

function AddMenu({
  newGroup,
  changed,
}: {
  newGroup: NewGroup;
  changed: () => void;
}) {
  const pop = usePopover();
  const [error, setError] = useState("");
  // Like the old app: no dialog, the group is made at once and its settings open.
  const newChat = async () => {
    setError("");
    try {
      const g = await api.createGroupChat();
      pop.setOpen(false);
      changed();
      go(`#/manage/bot/${g.id}`);
    } catch (e) {
      setError(e instanceof Error ? e.message : "建不起來");
    }
  };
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
        <div className="rail-pop" ref={pop.popRef} role="menu">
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
          <button type="button" role="menuitem" onClick={() => void newChat()}>
            群組聊天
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
          {error ? <p className="error rail-pop-error">{error}</p> : null}
        </div>
      ) : null}
    </div>
  );
}

export function Rail(props: {
  search?: ReactNode;
  view: string;
  bots: Bot[];
  answering: Answering;
  groups: Group[];
  current?: number;
  changed: () => void;
  open: boolean;
  close: () => void;
  onLoggedOut: () => void;
}) {
  const install = useInstall();
  const { bots, answering, groups, current, changed, open, close } = props;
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
        <div className="rail-scroll">
          <div className="rail-tools">
            {props.search}
            <AddMenu newGroup={newGroup} changed={changed} />
          </div>
          {bots.length === 0 ? (
            <p className="sub rail-empty">還沒有 Bot</p>
          ) : (
            <ul className="pinned-grid">
              {pinned.map((b) => (
                <PinnedCell
                  key={b.id}
                  bot={b}
                  bots={bots}
                  answering={answering}
                  groups={groups}
                  changed={changed}
                  newGroup={newGroup}
                  current={current}
                />
              ))}
            </ul>
          )}
          <BotGroups
            bots={bots}
            answering={answering}
            groups={groups}
            current={current}
            changed={changed}
            newGroup={newGroup}
          />
          <ul className="entries">
            {VIEWS.filter((v) => v.ready).map(({ id, label, Icon }) => (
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
        </div>
        <div className="rail-fade" aria-hidden="true" />
        <InstallCard install={install} />
        <div className="rail-foot">
          <YouMenu install={install} loggedOut={props.onLoggedOut} />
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
      </nav>
      <InstallDialog install={install} />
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
