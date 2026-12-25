import { Eye, Play } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useT } from "../../i18n";
import type { NodeKind, Watch } from "../../lib/api/flows";
import {
  flowWatchApi,
  type LastLook,
  type Look,
} from "../../lib/api/flowWatch";
import {
  type Rule,
  type ScheduleState,
  scheduleApi,
} from "../../lib/api/schedule";
import { codedText } from "../../lib/codedText";
import { onServerEvent } from "../../lib/eventStream";
import { isEnter } from "../../lib/ime";
import { whenText } from "../../lib/scheduleRule";
import { Button } from "../../ui/Button";
import { FieldRow } from "../../ui/FieldRow";
import { Select } from "../../ui/Select";
import { TextField } from "../../ui/TextField";
import { reasonOf, toast } from "../../ui/toastStore";

/** How often a page can be looked at, in minutes. */
const OFTEN = [15, 30, 60, 360, 1440] as const;
type Often = `every${(typeof OFTEN)[number]}`;

/** How often to ask whether the first look at a page is done. */
const FIRST_LOOK_MS = 3000;

/** The rule for looking every so many minutes. */
export function ruleFor(often: Often): Rule {
  const minutes = Number(often.slice("every".length));
  if (minutes === 1440) return { freq: "days", time: "09:00" };
  return minutes > 60
    ? { freq: "hours", every: minutes / 60 }
    : { freq: "minutes", every: minutes };
}

/** Which choice a rule is; another one (a Bot set it) has none. */
export function oftenOf(rule: Rule | undefined): Often | null {
  const every = rule?.every ?? 1;
  const minutes =
    rule?.freq === "minutes"
      ? every
      : rule?.freq === "hours"
        ? every * 60
        : rule?.freq === "days" && every === 1
          ? 1440
          : 0;
  const at = OFTEN.find((m) => m === minutes);
  return at ? `every${at}` : null;
}

/** A line of text that is handed on when it is left or Enter is pressed, so a half-typed address is never watched. */
function Line({
  label,
  value,
  save,
  ...rest
}: {
  label: string;
  value: string;
  save: (v: string) => void;
  type?: string;
  placeholder?: string;
}) {
  const [text, setText] = useState(value);
  const [from, setFrom] = useState(value);
  if (from !== value) {
    setFrom(value);
    setText(value);
  }
  const done = () => {
    const v = text.trim();
    if (v !== value) save(v);
  };
  return (
    <FieldRow label={label} stacked>
      <TextField
        aria-label={label}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onBlur={done}
        onKeyDown={(e) => {
          if (isEnter(e)) done();
        }}
        {...rest}
      />
    </FieldRow>
  );
}

/**
 * 「現在看一次」: what the page shows now, or why it cannot be read. The button
 * stays the same one while the settings change: pressing it right after typing
 * leaves the field first, and a new button would miss the press.
 */
function LookNow({ watch }: { watch: Watch }) {
  const t = useT();
  const [got, setGot] = useState<{ of: Watch; look?: Look; wrong?: string }>();
  const [busy, setBusy] = useState(false);
  const go = () => {
    setBusy(true);
    setGot(undefined);
    flowWatchApi
      .look(watch)
      .then((look) => setGot({ of: watch, look }))
      .catch((e: unknown) => setGot({ of: watch, wrong: reasonOf(e) }))
      .finally(() => setBusy(false));
  };
  // what another page showed says nothing about this one
  const now =
    got?.of.url === watch.url && got.of.words === watch.words ? got : undefined;
  const look = now?.look;
  return (
    <>
      <Button onClick={go} disabled={busy || !watch.url} aria-busy={busy}>
        <Eye size={16} aria-hidden="true" />
        {t("flows.watchLook")}
      </Button>
      <div aria-live="polite">
        {now?.wrong ? <p className="ui-field-error">{now.wrong}</p> : null}
        {look ? (
          <div className="fl-tried">
            <span className="sub">
              {look.total
                ? t("flows.watchSees", { n: look.total })
                : t("flows.watchSeesNone")}
            </span>
            {look.total ? <p>{look.lines.join("\n")}</p> : null}
          </div>
        ) : null}
      </div>
    </>
  );
}

/** When the page was last looked at and last changed, and 「繼續盯」 when it was paused. */
function LastTime({ flowId, watch }: { flowId: number; watch: Watch }) {
  const t = useT();
  const [last, setLast] = useState<LastLook | null>(null);
  const [state, setState] = useState<ScheduleState | null>(null);
  const load = useCallback(() => {
    flowWatchApi
      .last(flowId)
      .then((r) => {
        setLast(r.last);
        setState(r.schedule);
      })
      .catch((e: unknown) => toast.failed(reasonOf(e)));
  }, [flowId]);
  useEffect(load, [load]);
  useEffect(
    () =>
      onServerEvent((ev) => {
        if (ev.kind.startsWith("flow.")) load();
      }),
    [load],
  );
  // what it saw of another page says nothing about this one
  const fresh = last?.url === watch.url && last.words === watch.words;
  // the first look at a page is no event, and just after an address is filled in the timer
  // may not even have taken it: ask until the look is there
  const waiting = watch.url !== "" && !state?.paused && !fresh;
  useEffect(() => {
    if (!waiting) return;
    const id = window.setInterval(load, FIRST_LOOK_MS);
    return () => window.clearInterval(id);
  }, [waiting, load]);
  if (state?.paused)
    return (
      <>
        <p className="ui-field-error">
          {state.paused_why
            ? t("flows.watchPaused", { why: codedText(state.paused_why) })
            : t("flows.watchPausedYou")}
        </p>
        <Button
          onClick={() =>
            void scheduleApi
              .resume(flowId)
              .then(load)
              .catch((e: unknown) => toast.failed(reasonOf(e)))
          }
        >
          <Play size={16} aria-hidden="true" />
          {t("flows.watchGoOn")}
        </Button>
      </>
    );
  if (!last || !fresh) return <p className="sub">{t("flows.watchFirst")}</p>;
  const when = (ms: number) => whenText(ms, Date.now(), t);
  return (
    <div>
      <p className="sub">
        {t("flows.watchLast", { when: when(last.checked_ms) })}
      </p>
      {last.changed_ms ? (
        <p className="sub">
          {t("flows.watchChanged", { when: when(last.changed_ms) })}
        </p>
      ) : null}
      {last.why ? (
        <p className="ui-field-error">{codedText(last.why)}</p>
      ) : null}
    </div>
  );
}

/** A 網頁有變化 trigger's settings: the page, the words that count on it, and how often to look. */
export function WatchFields({
  flowId,
  watch,
  rule,
  patch,
}: {
  flowId: number;
  watch: Watch;
  rule: Rule | undefined;
  patch: (p: Partial<NodeKind>) => void;
}) {
  const t = useT();
  const often = oftenOf(rule);
  return (
    <>
      <Line
        label={t("flows.watchUrl")}
        value={watch.url}
        save={(url) => patch({ watch: { ...watch, url } })}
        type="url"
        placeholder="https://"
      />
      <Line
        label={t("flows.watchWords")}
        value={watch.words}
        save={(words) => patch({ watch: { ...watch, words } })}
      />
      <p className="sub">{t("flows.watchWordsHint")}</p>
      <FieldRow label={t("flows.watchOften")} stacked>
        <Select
          label={t("flows.watchOften")}
          value={often ?? ("" as Often)}
          options={OFTEN.map((m) => ({
            value: `every${m}` as const,
            label: t(`flows.watchEvery.every${m}`),
          }))}
          onChange={(v) => patch({ rule: ruleFor(v) })}
        />
      </FieldRow>
      <LookNow watch={watch} />
      <LastTime flowId={flowId} watch={watch} />
    </>
  );
}
