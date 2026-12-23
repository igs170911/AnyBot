import { Search, Settings } from "lucide-react";
import { useState } from "react";
import { useT } from "../../i18n";
import type { Bot, Group } from "../../lib/api";
import { isEnter, isEscape } from "../../lib/ime";
import { useInstall } from "../../lib/install";
import { MOD } from "../../lib/modKey";
import { openPalette } from "../../lib/paletteStore";
import { go } from "../../lib/router";
import { useUpdateAvailable } from "../../lib/updateDot";
import { Dot } from "../../ui/Dot";
import { IconButton } from "../../ui/IconButton";
import { RowButton } from "../../ui/RowButton";
import { SearchField } from "../../ui/SearchField";
import { Splitter, useSideSplit } from "../../ui/Splitter";
import { RAIL } from "../../ui/sideWidth";
import { AddMenu } from "./AddMenu";
import { BotGroups } from "./BotGroups";
import { BotHead } from "./BotHead";
import type { NewGroup } from "./BotMenu";
import { PinnedCell } from "./BotRow";
import { GroupNameDialog } from "./GroupNameDialog";
import { InstallCard } from "./InstallCard";
import { InstallDialog } from "./InstallDialog";
import { NowEntry } from "./NowEntry";
import { RailEntries } from "./RailEntries";
import { firstFound, RailFound } from "./RailFound";
import { CompactRail } from "./railCompact";
import { sectionsOf, useFolds } from "./railState";
import type { Answering } from "./useAnswering";
import { useFound } from "./useFound";
import { useMinute } from "./useMinute";
import { YouMenu } from "./YouMenu";
import "./shell.css";
import "./railCompact.css";
import "./railTouch.css";

export function Rail(props: {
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
  const [everywhere, setEverywhere] = useState(false);
  // a Bot or a conversation was opened: the search did its job
  const here = `${current ?? ""}/${props.thread ?? ""}`;
  const [was, setWas] = useState(here);
  if (was !== here) {
    setWas(here);
    setQ("");
  }
  const found = useFound(q, everywhere ? undefined : current);
  useMinute();
  const folds = useFolds();
  const split = useSideSplit("rail");
  const compact = split !== null && split.value < RAIL.compact;
  const looking = q.trim() !== "" && !compact;
  const shared = { bots, answering, groups, changed, newGroup, current };
  const add = <AddMenu newGroup={newGroup} bots={bots} changed={changed} />;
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
          <div className="rail-top">
            <div className="rail-tools">
              {/* only faces: no room for a box, so the same search opens in the middle */}
              {compact ? (
                <IconButton
                  icon={Search}
                  label={t("shell.find.label")}
                  onClick={openPalette}
                />
              ) : (
                <SearchField
                  label={t("shell.find.label")}
                  placeholder={t("shell.find.short")}
                  keys={`${MOD} K`}
                  value={q}
                  onChange={setQ}
                  onKeyDown={(e) => {
                    if (isEscape(e)) setQ("");
                    const to = isEnter(e) && firstFound(bots, q, found);
                    if (to) go(to);
                  }}
                />
              )}
              {compact ? add : null}
            </div>
            <NowEntry
              on={props.view === "now"}
              compact={compact}
              close={close}
            />
            {compact || looking ? null : (
              <BotHead
                folds={folds}
                loose={sectionsOf(bots, groups).loose.length > 0}
              >
                {add}
              </BotHead>
            )}
          </div>
          <div className="rail-scroll">
            {looking ? (
              <RailFound
                {...shared}
                q={q}
                found={found}
                open={props.thread}
                everywhere={everywhere}
                setEverywhere={setEverywhere}
                done={() => {
                  setQ("");
                  close();
                }}
              />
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
                        {...shared}
                        open={props.thread}
                      />
                    ))}
                  </ul>
                )}
                <BotGroups {...shared} open={props.thread} folds={folds} />
              </>
            )}
          </div>
          <div className="rail-fade" aria-hidden="true" />
          <RailEntries view={props.view} compact={compact} close={close} />
          {/* only faces: no room for the card; 「你」 › 安裝成 App still installs */}
          {compact ? null : <InstallCard install={install} />}
          <div className="rail-foot">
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
            <YouMenu install={install} loggedOut={props.onLoggedOut} />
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
