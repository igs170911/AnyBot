import { ExternalLink } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useState } from "react";
import { useT } from "../../../i18n";
import { api, type Bot } from "../../../lib/api";
import type { SignInFor } from "../../../lib/api/mcp";
import { onServerEvent } from "../../../lib/eventStream";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { ErrorNote } from "../../../ui/ErrorNote";
import { FieldRow } from "../../../ui/FieldRow";
import { Skeleton } from "../../../ui/Skeleton";
import { TextField } from "../../../ui/TextField";
import { Toggle } from "../../../ui/Toggle";
import { reasonOf, toast } from "../../../ui/toastStore";

/** Whether the way back (`http://localhost`) reaches AnyBot from this browser. */
function sameComputer(): boolean {
  return ["localhost", "127.0.0.1", "[::1]"].includes(window.location.hostname);
}

/** The service's page to open, then waiting for the person to come back. */
function Away({
  label,
  page,
  ask,
}: {
  label: string;
  page: string;
  ask: () => void;
}) {
  const t = useT();
  const [opened, setOpened] = useState(false);
  const [back, setBack] = useState("");
  const [wrong, setWrong] = useState("");
  const [busy, setBusy] = useState(false);
  const paste = () => {
    setBusy(true);
    setWrong("");
    api.mcp
      .signInBack(back)
      .then(ask)
      .catch((e: unknown) => setWrong(reasonOf(e)))
      .finally(() => setBusy(false));
  };
  return (
    <>
      <p>{t("mcp.signIn.how", { name: label })}</p>
      <a
        className={opened ? "btn" : "btn primary"}
        href={page}
        target="_blank"
        rel="noopener noreferrer"
        onClick={() => setOpened(true)}
      >
        <ExternalLink size={16} aria-hidden="true" />
        {t("mcp.signIn.open", { name: label })}
      </a>
      {opened && sameComputer() ? (
        <p className="sub" role="status">
          {t("mcp.signIn.waiting")}
        </p>
      ) : null}
      {sameComputer() ? null : (
        <>
          <p className="sub">{t("mcp.signIn.other")}</p>
          <FieldRow label={t("mcp.signIn.paste")} stacked>
            <div className="mcp-back">
              <TextField
                aria-label={t("mcp.signIn.paste")}
                placeholder="http://localhost:"
                value={back}
                error={wrong || undefined}
                onChange={(e) => setBack(e.target.value)}
              />
              <Button onClick={paste} disabled={busy || !back.trim()}>
                {t("mcp.signIn.done")}
              </Button>
            </div>
          </FieldRow>
        </>
      )}
    </>
  );
}

/** Signed in: how many tools came with it, and which Bots get them. */
function Here({ id, bots }: { id: number; bots: Bot[] }) {
  const t = useT();
  const [mine, setMine] = useState<number[] | null>(null);
  const [said, setSaid] = useState("");
  const [wrong, setWrong] = useState("");
  const look = useCallback(() => {
    setWrong("");
    api.mcp
      .list()
      .then((all) => setMine(all.find((s) => s.id === id)?.bots ?? []))
      .catch((e: unknown) => setWrong(reasonOf(e)));
    api.mcp
      .test(id)
      .then((r) => setSaid(t("mcp.signIn.tools", { n: r.tools.length })))
      .catch((e: unknown) => setWrong(reasonOf(e)));
  }, [id, t]);
  useEffect(look, [look]);
  const give = (bot: number, on: boolean) => {
    const before = mine ?? [];
    const next = on ? [...before, bot] : before.filter((b) => b !== bot);
    setMine(next);
    api.mcp.setBots(id, next).catch((e: unknown) => {
      setMine(before);
      toast.failed(reasonOf(e));
    });
  };
  return (
    <>
      {wrong ? <ErrorNote text={wrong} retry={look} /> : null}
      <p role="status">{said || t("mcp.signIn.signedIn")}</p>
      <fieldset className="mcp-bots">
        <legend>{t("mcp.dialog.bots")}</legend>
        {bots.length === 0 ? (
          <p className="sub">{t("mcp.dialog.noBot")}</p>
        ) : null}
        {mine
          ? bots.map((b) => (
              <FieldRow key={b.id} label={b.name}>
                <Toggle
                  label={b.name}
                  on={mine.includes(b.id)}
                  onChange={(on) => give(b.id, on)}
                />
              </FieldRow>
            ))
          : null}
      </fieldset>
    </>
  );
}

/** Connect an app by signing in at its own page: go there, come back, pick the Bots. */
export function SignInDialog({
  what,
  label,
  bots,
  onClose,
}: {
  what: SignInFor;
  /** The app's name as the person knows it. */
  label: string;
  bots: Bot[];
  onClose: () => void;
}) {
  const t = useT();
  const [going, setGoing] = useState<{ page: string; key: string } | null>(
    null,
  );
  const [server, setServer] = useState<number | null>(null);
  const [wrong, setWrong] = useState("");
  const [asked] = useState(what);
  const begin = useCallback(() => {
    setWrong("");
    api.mcp
      .signIn(asked)
      .then(setGoing)
      .catch((e: unknown) => setWrong(reasonOf(e)));
  }, [asked]);
  useEffect(begin, [begin]);
  const key = going?.key;
  const ask = useCallback(() => {
    if (!key) return;
    api.mcp
      .signInState(key)
      .then((s) => setServer(s.server))
      .catch((e: unknown) => {
        setGoing(null);
        setWrong(reasonOf(e));
      });
  }, [key]);
  const waiting = key !== undefined && server === null;
  // listening from the moment the link shows: whoever comes back at once is noticed too
  useLayoutEffect(() => {
    if (!waiting) return;
    // the event says it is done; coming back to this page asks too, in case it was missed
    window.addEventListener("focus", ask);
    const stop = onServerEvent((e) => {
      if (e.kind === "mcp.changed") ask();
    });
    return () => {
      window.removeEventListener("focus", ask);
      stop();
    };
  }, [waiting, ask]);
  return (
    <Dialog
      title={
        server === null
          ? t("mcp.connectOne", { name: label })
          : t("mcp.signIn.ready", { name: label })
      }
      onClose={onClose}
      footer={
        <Button
          variant={server === null ? "secondary" : "primary"}
          onClick={onClose}
        >
          {t(server === null ? "common.cancel" : "mcp.signIn.done")}
        </Button>
      }
    >
      {wrong ? <ErrorNote text={wrong} retry={begin} /> : null}
      {server !== null ? (
        <Here id={server} bots={bots} />
      ) : going ? (
        <Away label={label} page={going.page} ask={ask} />
      ) : wrong ? null : (
        <Skeleton rows={2} />
      )}
    </Dialog>
  );
}
