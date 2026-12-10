import { Download } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useT } from "../../../i18n";
import {
  ApiError,
  api,
  type NeedState,
  type NeedsReport,
} from "../../../lib/api";
import { lacking, needName, needWhy } from "../../../lib/needs";
import { Button } from "../../../ui/Button";
import { ErrorNote } from "../../../ui/ErrorNote";
import { FieldRow } from "../../../ui/FieldRow";
import { Section } from "../../../ui/Section";
import { Skeleton } from "../../../ui/Skeleton";
import { StatusPill } from "../../../ui/StatusPill";
import "./needs.css";
import { NeedsCommand } from "./NeedsCommand";
import { NeedsPassword } from "./NeedsPassword";
import { TimezoneRow } from "./TimezoneRow";
import { useInstallNeeds } from "./useInstallNeeds";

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
  const [fetchError, setFetchError] = useState<string | null>(null);
  const [chromiumMb, setChromiumMb] = useState<number | null>(null);
  const [fetching, setFetching] = useState(false);
  const installer = useInstallNeeds(setReport);
  const { busy, command, install } = installer;
  const error = installer.error ?? fetchError;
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

  async function fetchChromium() {
    setFetching(true);
    setFetchError(null);
    try {
      const r = await api.installChromium();
      setReport(r.needs);
    } catch (e) {
      setFetchError(e instanceof ApiError ? e.message : String(e));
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
        {installer.needsPassword ? (
          <NeedsPassword
            busy={busy}
            wrong={installer.wrong}
            onInstall={(p) => void install(p)}
          />
        ) : null}
        {command ? (
          <NeedsCommand
            command={command}
            orTerminal={installer.needsPassword}
          />
        ) : null}
      </Section>
    </div>
  );
}
