import { GraduationCap } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useT } from "../../i18n";
import type { Showing } from "../../lib/api/show";
import { showApi } from "../../lib/api/show";
import { Button } from "../../ui/Button";
import { StatusPill } from "../../ui/StatusPill";
import { reasonOf, toast } from "../../ui/toastStore";
import { Takeover } from "./Takeover";
import { TeachDialog } from "./TeachDialog";

/** How often the number of steps is asked for while the person shows. */
const EVERY_MS = 1500;

/** What the person is showing the Bot in a conversation now, kept up to date while they do. */
function useShowing(thread: number | undefined) {
  const [showing, setShowing] = useState<Showing | null>(null);
  const on = showing?.on === true;
  const look = useCallback(() => {
    if (thread === undefined) return;
    showApi
      .now(thread)
      .then(setShowing)
      .catch(() => undefined);
  }, [thread]);
  useEffect(look, [look]);
  useEffect(() => {
    if (!on) return;
    const timer = setInterval(look, EVERY_MS);
    return () => clearInterval(timer);
  }, [on, look]);
  return { showing: on ? showing : null, setShowing };
}

/**
 * Under the Bot's picture: 「示範給 Bot 看」, and while the person drives 「你在操作」 with 「交還給 Bot」. While they show
 * something: how many steps are written down, 「示範好了」 (the steps, to be made into a skill) and 「不記了」.
 */
export function LiveFoot({
  thread,
  machine,
  here,
  taken,
  take,
}: {
  thread?: number;
  /** The machine whose screen it is; without one, the Bot's browser. */
  machine?: number;
  /** The picture is of the host: only what is done there can be written down. */
  here: boolean;
  taken: boolean;
  take: (taken: boolean) => Promise<unknown>;
}) {
  const t = useT();
  const { showing, setShowing } = useShowing(thread);
  const [done, setDone] = useState<Showing | null>(null);
  const change = (next: Promise<Showing>) =>
    void next.then(setShowing).catch((e) => toast.failed(reasonOf(e)));
  if (thread === undefined) return taken ? <Takeover take={take} /> : null;
  // it outlives the showing: the steps are over once the draft is made, and the draft waits to be kept
  const teach = done ? (
    <TeachDialog
      key="teach"
      thread={thread}
      showing={done}
      close={() => setDone(null)}
      learned={() => setShowing({ on: false, steps: [], full: false })}
    />
  ) : null;
  if (!(here || showing))
    return (
      <>
        {taken ? <Takeover take={take} /> : null}
        {teach}
      </>
    );
  if (!showing) {
    const start = (
      <Button
        variant={taken ? "ghost" : undefined}
        onClick={() => change(showApi.start(thread, machine))}
      >
        <GraduationCap size={16} aria-hidden="true" />
        {t("threads.live.show.start")}
      </Button>
    );
    return (
      <>
        {taken ? <Takeover take={take} more={start} /> : start}
        {teach}
      </>
    );
  }
  const finish = () => {
    // the dialog would be behind a picture in full screen
    if (document.fullscreenElement) void document.exitFullscreen();
    showApi
      .now(thread)
      .then(setDone)
      .catch((e) => toast.failed(reasonOf(e)));
  };
  return (
    <>
      <StatusPill status="running">
        {t("threads.live.show.on", { n: showing.steps.length })}
      </StatusPill>
      <span className="live-acts">
        <Button variant="ghost" onClick={() => change(showApi.stop(thread))}>
          {t("threads.live.show.stop")}
        </Button>
        <Button
          variant="primary"
          disabled={showing.steps.length === 0}
          onClick={finish}
        >
          {t("threads.live.show.done")}
        </Button>
      </span>
      {teach}
    </>
  );
}
