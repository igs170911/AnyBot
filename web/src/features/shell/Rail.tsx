import {
  Bot as BotIcon,
  Brain,
  FolderOpen,
  FolderPlus,
  LayoutTemplate,
  ListChecks,
  Plus,
  Settings,
  Upload,
  Users,
  Workflow,
} from "lucide-react";
import { type ComponentType, type ReactNode, useState } from "react";
import { type Key, useT } from "../../i18n";
import type { Bot, Group } from "../../lib/api";
import { useInstall } from "../../lib/install";
import { go } from "../../lib/router";
import { useUpdateAvailable } from "../../lib/updateDot";
import { MENU, MenuItem, MenuSep } from "../../ui/Menu";
import { botPack } from "../../ui/useBotPack";
import { usePopover } from "../../ui/usePopover";
import { BotFilter } from "./BotFilter";
import { BotGroups } from "./BotGroups";
import type { NewGroup } from "./BotMenu";
import { BotRow, PinnedCell } from "./BotRow";
import { GroupNameDialog } from "./GroupNameDialog";
import { InstallCard } from "./InstallCard";
import { InstallDialog } from "./InstallDialog";
import { NewDialog, type NewKind } from "./NewDialog";
import { NowEntry } from "./NowEntry";
import { byActivity, FILTER_FROM, matchBots } from "./railState";
import type { Answering } from "./useAnswering";
import { YouMenu } from "./YouMenu";
import "./shell.css";
import { Dot } from "../../ui/Dot";
import { IconButton } from "../../ui/IconButton";
import { RowButton } from "../../ui/RowButton";
import { Splitter, useSideSplit } from "../../ui/Splitter";
import { RAIL } from "../../ui/sideWidth";
import { CompactRail } from "./railCompact";

export const VIEWS: {
  id: string;
  label: Key;
  Icon: ComponentType<{ size?: number }>;
  /** Shown in the rail only once the feature exists; the routes stay. */
  ready: boolean;
  /** Where the entry opens, when not `#/<id>`; and the other views it covers. */
  href?: string;
  also?: string[];
}[] = [
  { id: "memory", label: "shell.views.memory", Icon: Brain, ready: true },
  // no rail entry (user, 12-13): pages belong to each Bot and open from its chat's 互動頁面 button;
  // the route stays so old links and the detail pages still open
  {
    id: "pages",
    label: "shell.views.pages",
    Icon: LayoutTemplate,
    ready: false,
  },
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
    ready: true,
    // 日程 is the area's first tab (wiki 19 ui-v9-auto-cal)
    href: "#/schedule",
    also: ["schedule"],
  },
  // no rail entry: 「現在」 (NowEntry) is where tasks are looked at (user, 12-23); this page is its
  // 「全部紀錄」
  {
    id: "activity",
    label: "shell.views.activity",
    Icon: ListChecks,
    ready: false,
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
      <IconButton
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
        icon={Plus}
        label={t("shell.add")}
      />
      {pop.open ? (
        <div className={MENU} ref={pop.popRef} role="menu">
          {(
            [
              ["bot", BotIcon, t("shell.addBot")],
              ["group", Users, t("shell.addGroupChat")],
            ] as const
          ).map(([kind, icon, label]) => (
            <MenuItem
              key={kind}
              icon={icon}
              label={label}
              onSelect={() => {
                pop.setOpen(false);
                setMaking(kind);
              }}
            />
          ))}
          <MenuItem
            icon={FolderPlus}
            label={t("shell.addSection")}
            onSelect={() => {
              pop.setOpen(false);
              newGroup(() => {});
            }}
          />
          <MenuSep />
          <MenuItem
            icon={Upload}
            label={t("ui.pack.import")}
            onSelect={() => {
              pop.setOpen(false);
              void pack.importFile();
            }}
          />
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
  /** The conversation open now. */
  thread?: number;
  changed: () => void;
  open: boolean;
  /** The window just crossed the phone breakpoint: no slide animation. */
  snap?: boolean;
  close: () => void;
  onLoggedOut: () => void;
}) {
  const t = useT();
  const update = useUpdateAvailable();
  const install = useInstall();
  const { bots, answering, groups, current, changed, open, close } = props;
  const [naming, setNaming] = useState<((g: Group) => void) | null>(null);
  const newGroup: NewGroup = (then) => setNaming(() => then);
  const pinned = bots.filter((b) => b.pinned);
  const [q, setQ] = useState("");
  const split = useSideSplit("rail");
  const compact = split !== null && split.value < RAIL.compact;
  // only faces: the filter box has no room (the search above finds a Bot by name)
  const filterable = bots.length > FILTER_FROM && !compact;
  const filtering = filterable && q.trim() !== "";
  const found = filtering ? byActivity(matchBots(bots, q)) : [];
  return (
    <>
      {open && (
        <RowButton
          className="scrim"
          aria-label={t("shell.closeMenu")}
          onClick={close}
        />
      )}
      <nav
        className={`rail rail-bots${open ? " open" : ""}${props.snap ? " snap" : ""}${compact ? " compact" : ""}`}
        aria-label={t("shell.sidebar")}
      >
        <CompactRail.Provider value={compact}>
          <div className="rail-scroll">
            <div className="rail-tools">
              {props.search}
              <AddMenu newGroup={newGroup} bots={bots} changed={changed} />
            </div>
            <NowEntry
              on={props.view === "now"}
              compact={compact}
              close={close}
            />
            {filterable ? <BotFilter value={q} onChange={setQ} /> : null}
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
                      open={props.thread}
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
                        open={props.thread}
                      />
                    ))}
                  </ul>
                )}
                <BotGroups
                  bots={bots}
                  answering={answering}
                  groups={groups}
                  current={current}
                  open={props.thread}
                  changed={changed}
                  newGroup={newGroup}
                />
              </>
            )}
            <ul className="entries">
              {VIEWS.filter((v) => v.ready).map(
                ({ id, label, Icon, href, also }) => (
                  <li key={id}>
                    <a
                      href={href ?? `#/${id}`}
                      className={
                        props.view === id || also?.includes(props.view)
                          ? "on"
                          : ""
                      }
                      onClick={close}
                      title={compact ? t(label) : undefined}
                      aria-label={compact ? t(label) : undefined}
                    >
                      <Icon size={18} />
                      <span className="rail-label">{t(label)}</span>
                    </a>
                  </li>
                ),
              )}
            </ul>
          </div>
          <div className="rail-fade" aria-hidden="true" />
          {/* only faces: no room for the card; 「你」 › 安裝成 App still installs */}
          {compact ? null : <InstallCard install={install} />}
          <div className="rail-foot">
            <YouMenu install={install} loggedOut={props.onLoggedOut} />
            <RowButton
              className="manage-link"
              title={compact ? t("shell.manage") : undefined}
              aria-label={compact ? t("shell.manage") : undefined}
              onClick={() => {
                close();
                go("#/manage/bot");
              }}
            >
              <Settings size={18} />
              <span className="rail-label">{t("shell.manage")}</span>
              {update ? <Dot label={t("update.dot")} /> : null}
            </RowButton>
          </div>
          {split ? <Splitter {...split} /> : null}
        </CompactRail.Provider>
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
