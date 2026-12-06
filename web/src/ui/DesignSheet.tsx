import { type Key, useT } from "../i18n";
import { Button } from "./Button";
import { DesignExtra } from "./DesignExtra";
import { DesignImport } from "./DesignImport";
import { DesignMore } from "./DesignMore";
import { DesignParts } from "./DesignParts";
import { DesignRich } from "./DesignRich";
import { DesignSchedule } from "./DesignSchedule";
import { SkillsLine } from "./SkillsLine";
import { StatusPill } from "./StatusPill";
import { ToastView } from "./Toast";
import "./design.css";

const SPACES = [
  ["--s1", 8],
  ["--s2", 12],
  ["--s3", 16],
  ["--s4", 24],
] as const;
const RADII = [
  ["--r1", "ui.design.r1"],
  ["--r2", "ui.design.r2"],
  ["--r3", "ui.design.r3"],
] as const satisfies readonly (readonly [string, Key])[];

/** `#/design`: every token and shared component on one page. */
export function DesignSheet() {
  const t = useT();
  return (
    <main className="ds">
      <h1>{t("ui.design.title")}</h1>
      <p className="ds-sub">{t("ui.design.sub")}</p>
      <div className="ds-grid">
        <section className="ds-card">
          <h2>{t("ui.design.spacing")}</h2>
          <div className="ds-bars">
            {SPACES.map(([v, n]) => (
              <i
                key={v}
                style={{
                  width: `calc(var(${v}) * 2)`,
                  height: `calc(var(${v}) * 2.4)`,
                }}
              >
                {n}
              </i>
            ))}
          </div>
          <h2>{t("ui.design.radii")}</h2>
          <div className="ds-radii">
            {RADII.map(([v, label]) => (
              <figure key={v}>
                <div style={{ borderRadius: `var(${v})` }} />
                <figcaption>{t(label)}</figcaption>
              </figure>
            ))}
          </div>
        </section>
        <section className="ds-card">
          <h2>{t("ui.design.buttons")}</h2>
          <div className="ds-row">
            <Button variant="primary">{t("ui.design.primary")}</Button>
            <Button>{t("ui.design.secondary")}</Button>
            <Button variant="ghost">{t("ui.design.text")}</Button>
            <Button variant="danger">{t("ui.design.delete")}</Button>
            <Button variant="primary" size="sm">
              {t("ui.design.small")}
            </Button>
          </div>
          <h2>{t("ui.design.fontSizes")}</h2>
          <p className="ds-t1">{t("ui.design.t1")}</p>
          <p className="ds-t2">{t("ui.design.t2")}</p>
          <p className="ds-t3">{t("ui.design.t3")}</p>
          <p className="ds-t4">{t("ui.design.t4")}</p>
          <p className="ds-t5">{t("ui.design.t5")}</p>
        </section>
        <section className="ds-card">
          <h2>{t("ui.design.statusColors")}</h2>
          <div className="ds-row">
            <StatusPill status="ok">{t("ui.design.ok")}</StatusPill>
            <StatusPill status="wait">{t("ui.design.wait")}</StatusPill>
            <StatusPill status="error">{t("ui.design.error")}</StatusPill>
            <StatusPill status="untested">{t("ui.design.untested")}</StatusPill>
            <StatusPill status="running">{t("ui.design.running")}</StatusPill>
          </div>
          <h2>{t("ui.design.feedback")}</h2>
          <div className="ds-toasts">
            <ToastView
              toast={{ id: 1, kind: "saved", text: t("ui.toast.saved") }}
            />
            <ToastView
              toast={{
                id: 2,
                kind: "error",
                text: t("ui.toast.failed", {
                  reason: t("ui.toast.unreachable"),
                }),
                retry: () => {},
              }}
            />
          </div>
        </section>
        <DesignParts />
        <DesignExtra />
        <DesignMore />
        <DesignImport />
        <DesignRich />
        <DesignSchedule />
        <section className="ds-card">
          <h2>{t("ui.design.botParts")}</h2>
          <SkillsLine botId={0} settings={{}} set={() => {}} />
        </section>
      </div>
    </main>
  );
}
