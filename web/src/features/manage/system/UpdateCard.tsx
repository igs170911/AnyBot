import { useCallback, useEffect, useState } from "react";
import { getLang, useT } from "../../../i18n";
import { ApiError, api, type UpdateStatus } from "../../../lib/api";
import { codedText } from "../../../lib/codedText";
import { onServerEvent } from "../../../lib/eventStream";
import { useSettingSync } from "../../../lib/settingSync";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { FieldRow } from "../../../ui/FieldRow";
import { Markdown } from "../../../ui/markdown/Markdown";
import { Note } from "../../../ui/Note";
import { Section } from "../../../ui/Section";
import { StatusPill } from "../../../ui/StatusPill";
import { Toggle } from "../../../ui/Toggle";
import { reasonOf, savingShown, toast } from "../../../ui/toastStore";
import { restartAndReturn } from "./restart";
import "./update.css";

/** An `err.*` code with its detail, in the current language. */
function errText(code: string, detail = ""): string {
  return codedText(`@i18n:${JSON.stringify({ code, params: { detail } })}`);
}

/** What changed in the new version, in this language when the release says it. */
function notesOf(s: UpdateStatus, lang: string): string {
  const notes = s.checked?.notes ?? {};
  return notes[lang] ?? notes["zh-TW"] ?? Object.values(notes)[0] ?? "";
}

/** The version line: this version, and whether a newer one is there. */
function VersionLine({ s }: { s: UpdateStatus }) {
  const t = useT();
  const latest = s.checked?.latest;
  let state = t("update.latest");
  if (!s.source_set) state = t("update.noSource");
  else if (!s.checked) state = t("update.never");
  return (
    <div className="update-version">
      <span>{s.current}</span>
      {s.available && latest ? (
        <StatusPill status="wait">
          {t("update.available", { version: latest })}
        </StatusPill>
      ) : (
        <span className="sub">{state}</span>
      )}
    </div>
  );
}

/** How the last check and the last update went, when there is something to say. */
function LastNotes({ s }: { s: UpdateStatus }) {
  const t = useT();
  const last = s.last;
  return (
    <>
      {s.checked?.error ? (
        <Note>
          {t("update.checkFailed", {
            why: errText(s.checked.error, s.checked.detail),
          })}
        </Note>
      ) : null}
      {last?.kind === "update.failed" ? (
        <Note>{t("update.failed", { why: last.why ?? "" })}</Note>
      ) : null}
      {last?.kind === "update.done" && last.to === s.current ? (
        <span className="sub">{t("update.done", { version: last.to })}</span>
      ) : null}
    </>
  );
}

/**
 * 「更新」 (FR-set-26): this version, checking every day or now, what the
 * new version changed, and 「更新」 (a backup first, then a restart into it).
 */
export function UpdateCard() {
  const t = useT();
  const [s, setS] = useState<UpdateStatus | null>(null);
  const [checking, setChecking] = useState(false);
  const [asking, setAsking] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [installer, setInstaller] = useState("");
  const [error, setError] = useState("");

  const load = useCallback(() => {
    api
      .updateStatus()
      .then(setS)
      .catch(() => undefined);
  }, []);
  useEffect(load, [load]);
  useSettingSync((c) => c.key.startsWith("update."), load);
  // the daily check, or a check in another tab
  useEffect(
    () => onServerEvent((e) => e.kind.startsWith("update.") && load()),
    [load],
  );

  async function check() {
    setChecking(true);
    try {
      setS(await api.checkUpdate());
    } catch (e) {
      toast.failed(reasonOf(e), () => void check());
      load();
    }
    setChecking(false);
  }

  async function install() {
    setAsking(false);
    setInstalling(true);
    setError("");
    try {
      if (s?.package) {
        const result = await api.installUpdate();
        setInstaller(result.package ?? "");
        setInstalling(false);
        return;
      }
      await restartAndReturn(
        (url) => window.location.assign(url),
        () => window.location.reload(),
        undefined,
        api.installUpdate,
      );
    } catch (e) {
      setInstalling(false);
      setError(e instanceof ApiError ? e.message : reasonOf(e));
    }
  }

  if (!s) return null;
  const latest = s.checked?.latest ?? "";
  return (
    <div data-testid="update-card">
      <Section
        title={t("update.title")}
        action={
          <Button
            size="sm"
            onClick={() => void check()}
            disabled={checking || installing || !s.source_set}
          >
            {t("update.check")}
          </Button>
        }
      >
        <FieldRow label={t("update.version")}>
          <div className="sys-stack">
            <VersionLine s={s} />
            <LastNotes s={s} />
          </div>
        </FieldRow>
        <FieldRow label={t("update.auto")}>
          <Toggle
            label={t("update.auto")}
            on={s.auto_check}
            onChange={(v) => {
              const show = (auto_check: boolean) =>
                setS((now) => now && { ...now, auto_check });
              void savingShown(
                () => api.putSetting("update.auto_check", v),
                { show: () => show(v), back: () => show(!v) },
                t("update.autoSaved"),
              );
            }}
          />
        </FieldRow>
        {s.available ? (
          <>
            <FieldRow label={t("update.notes")}>
              <div className="update-notes">
                <Markdown text={notesOf(s, getLang())} />
              </div>
            </FieldRow>
            <FieldRow label="">
              <div className="sys-stack">
                <Button
                  variant="primary"
                  onClick={() => setAsking(true)}
                  disabled={installing}
                >
                  {installing ? t("update.installing") : t("update.install")}
                </Button>
                {installer ? (
                  <Note>
                    {t(
                      s.package?.startsWith("linux-")
                        ? "update.packageLinux"
                        : "update.packageReady",
                      { path: installer },
                    )}
                  </Note>
                ) : null}
                {error ? (
                  <p className="error" role="alert">
                    {error}
                  </p>
                ) : null}
              </div>
            </FieldRow>
          </>
        ) : null}
      </Section>
      {asking ? (
        <Dialog
          title={t("update.confirmTitle", { version: latest })}
          onClose={() => setAsking(false)}
          confirm={{
            label: t("update.install"),
            onClick: () => void install(),
          }}
        >
          <p>{t(s.package ? "update.packageConfirm" : "update.confirmBody")}</p>
        </Dialog>
      ) : null}
    </div>
  );
}
