import { useCallback, useEffect, useState } from "react";
import { getLang, useT } from "../i18n";
import {
  ApiError,
  api,
  type ImportBatch,
  type ImportPreview,
  type ImportProgress,
  type ImportReport,
  type InstallCard,
} from "../lib/api";
import { codedText } from "../lib/codedText";
import { Button } from "./Button";
import { Dialog } from "./Dialog";
import { FieldRow } from "./FieldRow";
import { ImportPreviewView, ImportReportView } from "./importViews";
import { SkillConfirm } from "./SkillConfirm";
import { TextField } from "./TextField";
import { reasonOf, toast } from "./toastStore";

type View = "pick" | "preview" | "running" | "report";

const POLL_MS = 500;

/** A report that came back whole (an old batch may have none). */
function reportOf(b: ImportBatch | undefined): ImportReport | null {
  return b && "counts" in b.report ? (b.report as ImportReport) : null;
}

/**
 * 「從舊版匯入」 (wiki 22): the old folder → the preview (nothing written)
 * → the import with its progress (a backup first) → the report, with the
 * skills waiting for a yes and 「撤銷這次匯入」. `done` runs after an import
 * finished (the first-run steps go on to the chat).
 */
export function ImportDialog({
  onClose,
  done,
}: {
  onClose: () => void;
  done?: () => void;
}) {
  const t = useT();
  const [view, setView] = useState<View>("pick");
  const [path, setPath] = useState("");
  const [found, setFound] = useState<string | null>(null);
  const [last, setLast] = useState<ImportBatch | undefined>();
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [progress, setProgress] = useState<ImportProgress | null>(null);
  const [batch, setBatch] = useState<ImportBatch | undefined>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [card, setCard] = useState<InstallCard | null>(null);
  const [asking, setAsking] = useState(false);
  const [notice, setNotice] = useState("");
  const [handled, setHandled] = useState<number[]>([]);

  const load = useCallback(async () => {
    const o = await api.importOverview();
    setFound(o.found);
    setPath((p) => p || o.found || "");
    setLast(o.batches[0]);
    return o;
  }, []);
  useEffect(() => {
    load()
      .then((o) => {
        if (o.progress?.state === "running") {
          setProgress(o.progress);
          setView("running");
        }
      })
      .catch(() => undefined);
  }, [load]);

  // while it runs, ask how it does; at the end show the report
  useEffect(() => {
    if (view !== "running") return;
    const timer = window.setInterval(() => {
      load()
        .then((o) => {
          setProgress(o.progress);
          if (o.progress && o.progress.state !== "running") {
            setBatch(o.batches.find((b) => b.id === o.progress?.batch));
            setView("report");
            if (o.progress.state === "done") done?.();
          }
        })
        .catch(() => undefined);
    }, POLL_MS);
    return () => window.clearInterval(timer);
  }, [view, load, done]);

  async function look() {
    setBusy(true);
    setError("");
    try {
      setPreview(await api.importPreview(path.trim()));
      setView("preview");
    } catch (e) {
      setError(e instanceof ApiError ? e.message : reasonOf(e));
    }
    setBusy(false);
  }

  async function go() {
    setBusy(true);
    setError("");
    try {
      await api.importStart(path.trim());
      setProgress(null);
      setView("running");
    } catch (e) {
      setError(e instanceof ApiError ? e.message : reasonOf(e));
    }
    setBusy(false);
  }

  async function takeBack() {
    if (!batch) return;
    setAsking(false);
    try {
      const r = await api.importUndo(batch.id);
      setNotice(t("oldImport.undone", { n: r.removed }));
      await load();
      setView("pick");
    } catch (e) {
      toast.failed(reasonOf(e), () => void takeBack());
    }
  }

  async function openSkill(id: number) {
    try {
      setCard(await api.pendingSkill(id));
    } catch (e) {
      toast.failed(reasonOf(e), () => void openSkill(id));
    }
  }

  const whole = reportOf(batch);
  const report = whole && {
    ...whole,
    skills_pending: whole.skills_pending.filter((s) => !handled.includes(s.id)),
  };
  const finish = (id: number) => {
    setHandled((h) => [...h, id]);
    setCard(null);
  };
  const footer =
    view === "preview" ? (
      <>
        <Button onClick={() => setView("pick")}>{t("oldImport.back")}</Button>
        <Button variant="primary" onClick={() => void go()} disabled={busy}>
          {t("oldImport.go")}
        </Button>
      </>
    ) : view === "running" ? (
      <Button onClick={onClose}>{t("oldImport.close")}</Button>
    ) : view === "report" ? (
      <>
        {batch?.state === "done" ? (
          <Button onClick={() => setAsking(true)}>{t("oldImport.undo")}</Button>
        ) : null}
        <Button variant="primary" onClick={onClose}>
          {t("oldImport.close")}
        </Button>
      </>
    ) : undefined;

  return (
    <>
      <Dialog
        title={t("oldImport.title")}
        onClose={onClose}
        wide
        footer={footer}
        confirm={
          view === "pick"
            ? {
                label: t("oldImport.preview"),
                onClick: () => void look(),
                disabled: busy || !path.trim(),
              }
            : undefined
        }
      >
        {view === "pick" ? (
          <div className="imp-body">
            <FieldRow label={t("oldImport.folder")} stacked>
              <TextField
                aria-label={t("oldImport.folder")}
                className="imp-path"
                value={path}
                placeholder={t("oldImport.folderHint")}
                onChange={(e) => setPath(e.target.value)}
              />
            </FieldRow>
            <p className="sub">
              {found ? t("oldImport.found") : t("oldImport.docker")}
            </p>
            {notice ? (
              <p className="sub" role="status">
                {notice}
              </p>
            ) : null}
            {last && last.state !== "running" ? (
              <FieldRow label={t("oldImport.last")}>
                <div className="imp-last">
                  <span className="sub">
                    {t("oldImport.lastWhen", {
                      when: new Date(last.started_ms).toLocaleString(getLang()),
                      state: t(`oldImport.state_${last.state}`),
                    })}
                  </span>
                  {reportOf(last) ? (
                    <Button
                      onClick={() => {
                        setBatch(last);
                        setView("report");
                      }}
                    >
                      {t("oldImport.seeReport")}
                    </Button>
                  ) : null}
                </div>
              </FieldRow>
            ) : null}
          </div>
        ) : null}
        {view === "preview" && preview ? (
          <ImportPreviewView p={preview} />
        ) : null}
        {view === "running" ? (
          <p className="imp-progress" role="status">
            {t("oldImport.running")}
            {progress
              ? ` · ${t("oldImport.progress", {
                  step: t(
                    `oldImport.step_${progress.step}` as "oldImport.step_bots",
                  ),
                  done: progress.done,
                  total: progress.total,
                })}`
              : ""}
          </p>
        ) : null}
        {view === "report" ? (
          <>
            {progress?.state === "failed" && progress.batch === batch?.id ? (
              <p className="error" role="alert">
                {t("oldImport.failed", { why: codedText(progress.why ?? "") })}
              </p>
            ) : null}
            {report ? (
              <ImportReportView
                r={report}
                onSkill={(id) => void openSkill(id)}
              />
            ) : null}
          </>
        ) : null}
        {error ? (
          <p className="error" role="alert">
            {error}
          </p>
        ) : null}
      </Dialog>
      {asking ? (
        <Dialog
          title={t("oldImport.undoTitle")}
          onClose={() => setAsking(false)}
          confirm={{
            label: t("oldImport.undoGo"),
            variant: "danger",
            onClick: () => void takeBack(),
          }}
        >
          <p>{t("oldImport.undoBody")}</p>
        </Dialog>
      ) : null}
      {card ? (
        <SkillConfirm
          card={card}
          close={() => finish(card.id)}
          installed={() => finish(card.id)}
        />
      ) : null}
    </>
  );
}
