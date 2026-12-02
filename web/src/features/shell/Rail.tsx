import {
  Brain,
  FolderOpen,
  ListChecks,
  Plus,
  Settings,
  Workflow,
} from "lucide-react";
import { type ComponentType, type ReactNode, useState } from "react";
import { type Key, useT } from "../../i18n";
import { badgeCount } from "../../lib/activityState";
import type { Bot, Group } from "../../lib/api";
import { useInstall } from "../../lib/install";
import { go } from "../../lib/router";
import { useTaskCounts } from "../../lib/useTaskCounts";
import { botPack } from "../../ui/useBotPack";
import { InstallCard } from "../pwa/InstallCard";
import { InstallDialog } from "../pwa/InstallDialog";
import { BotFilter } from "./BotFilter";
import { BotGroups } from "./BotGroups";
import type { NewGroup } from "./BotMenu";
import { BotRow, PinnedCell } from "./BotRow";
import { GroupNameDialog } from "./GroupNameDialog";
import { NewDialog, type NewKind } from "./NewDialog";
import { byActivity, FILTER_FROM, matchBots } from "./railState";
import type { Answering } from "./useAnswering";
import { usePopover } from "./usePopover";
import { YouMenu } from "./YouMenu";
import "./shell.css";

export const VIEWS: {
  id: string;
  label: Key;
  Icon: ComponentType<{ size?: number }>;
  /** Shown in the rail only once the feature exists; the routes stay. */
  ready: boolean;
}[] = [
  { id: "memory", label: "shell.views.memory", Icon: Brain, ready: false },
  {
    id: "outputs",
    label: "shell.views.outputs",
    Icon: FolderOpen,
    ready: true,
  },
  {
    id: "automation",
    label: "shell.views.automation",
    Icon: Workflow,
    ready: false,
  },
  {
    id: "activity",
    label: "shell.views.activity",
    Icon: ListChecks,
    ready: true,
  },
];

function AddMenu({
  newGroup,
  bots,
  changed,
}: {
  newGroup: NewGroup;
  bots: Bot[];
  changed: () => void;
}) {
  const t = useT();
  const pop = usePopover();
  const [making, setMaking] = useState<NewKind | null>(null);
  const pack = botPack(changed);
  return (
    <div ref={pop.ref} className="add-menu">
      <button
        type="button"
        className="icon-btn"
        aria-label={t("shell.add")}
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
      >
        <Plus size={18} />
      </button>
      {pop.open ? (
        <div className="rail-pop" ref={pop.popRef} role="menu">
          {(
            [
              ["bot", t("shell.addBot")],
              ["group", t("shell.addGroupChat")],
            ] as const
          ).map(([kind, label]) => (
            <button
              key={kind}
              type="button"
              role="menuitem"
              onClick={() => {
                pop.setOpen(false);
                setMaking(kind);
              }}
            >
              {label}
            </button>
          ))}
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              pop.setOpen(false);
              newGroup(() => {});
            }}
          >
            {t("shell.addSection")}
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              pop.setOpen(false);
              void pack.importFile();
            }}
          >
            {t("ui.pack.import")}
          </button>
        </div>
      ) : null}
      {making ? (
        <NewDialog
          start={making}
          bots={bots}
          close={() => setMaking(null)}
          changed={changed}
        />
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
  const t = useT();
  const install = useInstall();
  const tasks = badgeCount(useTaskCounts());
  const { bots, answering, groups, current, changed, open, close } = props;
  const [naming, setNaming] = useState<((g: Group) => void) | null>(null);
  const newGroup: NewGroup = (then) => setNaming(() => then);
  const pinned = bots.filter((b) => b.pinned);
  const [q, setQ] = useState("");
  const filtering = bots.length > FILTER_FROM && q.trim() !== "";
  const found = filtering ? byActivity(matchBots(bots, q)) : [];
  return (
    <>
      {open && (
        <button
          type="button"
          className="scrim"
          aria-label={t("shell.closeMenu")}
          onClick={close}
        />
      )}
      <nav
        className={`rail${open ? " open" : ""}`}
        aria-label={t("shell.sidebar")}
      >
        <div className="rail-scroll">
          <div className="rail-tools">
            {props.search}
            <AddMenu newGroup={newGroup} bots={bots} changed={changed} />
          </div>
          {bots.length > FILTER_FROM ? (
            <BotFilter value={q} onChange={setQ} />
          ) : null}
          {filtering ? (
            found.length === 0 ? (
              <p className="sub rail-empty">{t("shell.filterNone")}</p>
            ) : (
              <ul className="bot-filter-list">
                {found.map((b) => (
                  <BotRow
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
            )
          ) : (
            <>
              {bots.length === 0 ? (
                <p className="sub rail-empty">{t("shell.railEmpty")}</p>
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
            </>
          )}
          <ul className="entries">
            {VIEWS.filter((v) => v.ready).map(({ id, label, Icon }) => (
              <li key={id}>
                <a
                  href={`#/${id}`}
                  className={props.view === id ? "on" : ""}
                  onClick={close}
                >
                  <Icon size={18} />
                  {t(label)}
                  {id === "activity" && tasks > 0 ? (
                    <span
                      className="rail-badge"
                      title={t("shell.taskBadge", { n: tasks })}
                    >
                      {tasks}
                    </span>
                  ) : null}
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
            {t("shell.manage")}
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
