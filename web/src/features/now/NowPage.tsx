import { CircleCheck, Search } from "lucide-react";
import { useEffect, useState } from "react";
import { flushSync } from "react-dom";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import type { Now } from "../../lib/api/now";
import { projectName } from "../../lib/api/projects";
import { type FillIn, selectIn } from "../../lib/fillIn";
import { refreshNow, useNow } from "../../lib/nowStore";
import { openPalette } from "../../lib/paletteStore";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { FilterBar } from "../../ui/FilterBar";
import { IconButton } from "../../ui/IconButton";
import { Page } from "../../ui/Page";
import { Select } from "../../ui/Select";
import { Skeleton } from "../../ui/Skeleton";
import { PHONE, useMedia } from "../../ui/useMedia";
import { AskBox } from "./AskBox";
import { Board } from "./Board";
import { Ideas } from "./Ideas";
import type { DrawRow } from "./NowRows";
import { RecoveryRow } from "./RecoveryRow";
import { Upcoming } from "./Upcoming";
import "./now.css";

/** 「等了 4 分鐘」 moves on, and so does how far a running one got. */
const TICK_MS = 30_000;

/** Room for three columns beside the rail. */
const WIDE = "(min-width: 1200px)";

/** The project folders the work on the page is in. */
function projectsIn(now: Now): string[] {
  const all = [...now.todo, ...now.waiting, ...now.running, ...now.recent];
  const dirs = all.flatMap((w) => (w.project === null ? [] : [w.project]));
  return [...new Set(dirs)].sort();
}

/**
 * 「現在」: all work, across every Bot, on one page: write it down or start it, drag it to where it
 * is to go, answer what waits, put away what is done.
 */
export function NowPage({ bots, draw }: { bots: Bot[]; draw: DrawRow }) {
  const t = useT();
  const phone = useMedia(PHONE);
  const wide = useMedia(WIDE);
  const { now: data, failed } = useNow();
  const [text, setText] = useState("");
  const [at, setAt] = useState(() => Date.now());
  const [chosen, setChosen] = useState("");
  useEffect(() => {
    // a conversation looked at since then is no longer new: that sends no event
    void refreshNow();
    const id = window.setInterval(() => {
      setAt(Date.now());
      void refreshNow();
    }, TICK_MS);
    return () => window.clearInterval(id);
  }, []);
  const now = Math.max(at, Date.now());
  const nothing =
    data !== null && Object.values(data).every((list) => list.length === 0);
  const projects = data ? projectsIn(data) : [];
  // the last work of a project went away: all of it again
  const project = projects.includes(chosen) ? chosen : null;
  const take = (idea: FillIn) => {
    // the words are in the box before the caret goes to the part to type over
    flushSync(() => setText(idea.text));
    const end = idea.text.length;
    selectIn(
      document.querySelector<HTMLTextAreaElement>(".now-ask textarea"),
      idea.select ?? { from: end, to: end },
    );
  };
  return (
    <Page
      kind="board"
      title={t("now.title")}
      actions={
        // a computer has the same search at the top of the rail
        phone ? (
          <IconButton
            icon={Search}
            label={t("shell.find.label")}
            onClick={openPalette}
          />
        ) : undefined
      }
    >
      <AskBox bots={bots} text={text} setText={setText} project={project} />
      {projects.length > 0 ? (
        <FilterBar
          selects={
            <Select
              label={t("now.whichProject")}
              value={project ?? ""}
              options={[
                { value: "", label: t("now.allProjects") },
                ...projects.map((p) => ({ value: p, label: projectName(p) })),
              ]}
              onChange={setChosen}
            />
          }
        />
      ) : null}
      {failed ? (
        <ErrorNote text={t("now.failed")} retry={() => void refreshNow()} />
      ) : null}
      {!data && !failed ? <Skeleton /> : null}
      {nothing ? (
        <EmptyState icon={CircleCheck} text={t("now.nothing")} />
      ) : null}
      {data && !nothing ? (
        <Board
          now={now}
          data={data}
          bots={bots}
          draw={draw}
          project={project}
          wide={wide}
        />
      ) : null}
      <Upcoming now={now} />
      {nothing && bots.length > 0 ? <Ideas pick={take} /> : null}
      <RecoveryRow />
    </Page>
  );
}
