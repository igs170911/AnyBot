import { Copy, Download } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useT } from "../../../i18n";
import {
  ApiError,
  api,
  type NeedState,
  type NeedsReport,
} from "../../../lib/api";
import { copyText } from "../../../lib/clipboard";
import { lacking, needName, needWhy } from "../../../lib/needs";
import { Button } from "../../../ui/Button";
import { ErrorNote } from "../../../ui/ErrorNote";
import { FieldRow } from "../../../ui/FieldRow";
import { IconButton } from "../../../ui/IconButton";
import { Section } from "../../../ui/Section";
import { Skeleton } from "../../../ui/Skeleton";
import { StatusPill } from "../../../ui/StatusPill";
import { TextField } from "../../../ui/TextField";
import "./needs.css";
import { TimezoneRow } from "./TimezoneRow";

function NeedRow({
  need,
  chromiumMb,
  fetching,
  onFetch,
}: {
  need: NeedState;
  chromiumMb: number | null;
  fetching: boolean;
  onFetch: () => void;
}) {
  const t = useT();
  const pill =
    need.state === "ok" ? (
      <StatusPill status="ok">{t("system.needs.have")}</StatusPill>
    ) : need.state === "old" ? (
      <StatusPill status="wait">
        {t("system.needs.old", { version: need.version ?? "" })}
      </StatusPill>
    ) : (
      <StatusPill status="error">{t("system.needs.missing")}</StatusPill>
    );
  return (
    <div data-need={need.id} data-state={need.state}>
      <FieldRow label={needName(need.id)}>
        <div className="needs-state">
          {pill}
          {need.state === "ok" ? null : (
            <span className="sub">{needWhy(need.id)}</span>
          )}
          {need.id === "browser" &&
          need.state !== "ok" &&
          chromiumMb !== null ? (
            <Button
              size="sm"
              disabled={fetching}
              onClick={onFetch}
              data-testid="download-chromium"
            >
              <Download size={16} />
              {fetching
                ? t("system.needs.chromiumBusy")
                : t("system.needs.chromium", { mb: chromiumMb })}
            </Button>
          ) : null}
        </div>
      </FieldRow>
    </div>
  );
}

/** 「這台電腦」: its time zone (FR-set-14), what AnyBot needs here, what is missing and why, and 「安裝」 (FR-set-34). */
export function NeedsCard() {
  const t = useT();
  const [report, setReport] = useState<NeedsReport | null>(null);
  const [failed, setFailed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [command, setCommand] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [needsPassword, setNeedsPassword] = useState(false);
  const [password, setPassword] = useState("");
  const [wrong, setWrong] = useState<string | null>(null);
  const [chromiumMb, setChromiumMb] = useState<number | null>(null);
  const [fetching, setFetching] = useState(false);
  const load = useCallback(() => {
    setFailed(false);
    api
      .needs()
      .then((r) => {
        setReport(r.needs);
        setChromiumMb(r.chromium_mb ?? null);
      })
      .catch(() => setFailed(true));
  }, []);
  useEffect(load, [load]);

  async function install(withPassword?: string) {
    setBusy(true);
    setError(null);
    setWrong(null);
    setCopied(false);
    try {
      const r = await api.installNeeds(withPassword);
      setReport(r.needs);
      setCommand(r.command);
      setNeedsPassword(r.needs_password === true);
      if (r.failed) setError(r.failed);
    } catch (e) {
      if (e instanceof ApiError && e.status === 400) {
        setWrong(e.message);
      } else {
        setError(e instanceof ApiError ? e.message : String(e));
      }
    }
    setPassword("");
    setBusy(false);
  }

  async function fetchChromium() {
    setFetching(true);
    setError(null);
    try {
      const r = await api.installChromium();
      setReport(r.needs);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : String(e));
    }
    setFetching(false);
  }

  const missing = lacking(report ?? undefined);
  const action =
    missing.length > 0 ? (
      <Button size="sm" disabled={busy} onClick={() => void install()}>
        <Download size={16} />
        {busy ? t("system.needs.installing") : t("system.needs.install")}
      </Button>
    ) : undefined;
  return (
    <div data-testid="needs-card">
      <Section
        title={t("system.needs.title")}
        hint={
          report && missing.length === 0 ? t("system.needs.allHere") : undefined
        }
        action={action}
      >
        <TimezoneRow />
        {failed ? (
          <ErrorNote text={t("system.needs.loadFailed")} retry={load} />
        ) : null}
        {!report && !failed ? <Skeleton /> : null}
        {report?.items.map((n) => (
          <NeedRow
            key={n.id}
            need={n}
            chromiumMb={chromiumMb}
            fetching={fetching}
            onFetch={() => void fetchChromium()}
          />
        ))}
        {error ? (
          <ErrorNote
            text={t("system.needs.failed", { why: error })}
            retry={() => void install()}
          />
        ) : null}
        {needsPassword ? (
          <form
            className="needs-command"
            data-testid="needs-password"
            onSubmit={(e) => {
              e.preventDefault();
              if (password) void install(password);
            }}
          >
            <p className="sub">{t("system.needs.passwordHint")}</p>
            <div className="needs-command-row">
              <TextField
                type="password"
                autoComplete="off"
                aria-label={t("system.needs.password")}
                placeholder={t("system.needs.password")}
                value={password}
                error={wrong ?? undefined}
                onChange={(e) => setPassword(e.target.value)}
              />
              <Button size="sm" type="submit" disabled={busy || !password}>
                <Download size={16} />
                {busy
                  ? t("system.needs.installing")
                  : t("system.needs.install")}
              </Button>
            </div>
          </form>
        ) : null}
        {command ? (
          <div className="needs-command" data-testid="needs-command">
            <p className="sub">
              {needsPassword
                ? t("system.needs.orTerminal")
                : t("system.needs.needRoot")}
            </p>
            <div className="needs-command-row">
              <code>{command}</code>
              <IconButton
                icon={Copy}
                label={t("system.needs.copy")}
                onClick={() => void copyText(command).then(setCopied)}
              />
            </div>
            {copied ? (
              <p className="sub" role="status">
                {t("system.needs.copied")}
              </p>
            ) : null}
          </div>
        ) : null}
      </Section>
    </div>
  );
}
