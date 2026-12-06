import { useT } from "../i18n";
import { humanBytes } from "../lib/activityState";
import type { ImportPreview, ImportReport } from "../lib/api";
import { codedText } from "../lib/codedText";
import { Button } from "./Button";
import { Disclosure } from "./Disclosure";
import { FieldRow } from "./FieldRow";
import { ListRow } from "./ListRow";
import { Note } from "./Note";
import "./importDialog.css";

type T = ReturnType<typeof useT>;

/** 「例行任務 2、工作流 1」 */
function otherList(t: T, other: { kind: string; count: number }[]): string {
  return other
    .map((o) =>
      t(`oldImport.kind_${o.kind}` as Parameters<T>[0], { n: o.count }),
    )
    .join(t("common.comma"));
}

/** What stays behind, and why. */
function Left({ left }: { left: ImportPreview["skipped"] }) {
  const t = useT();
  if (left.length === 0) return null;
  return (
    <Disclosure title={t("oldImport.left")}>
      <ul className="imp-left">
        {left.map((s) => (
          <li key={s.name}>
            <span className="mono">{s.name}</span>
            <span className="sub">
              {t(`oldImport.why_${s.why}` as Parameters<T>[0])} ·{" "}
              {humanBytes(s.bytes)}
            </span>
          </li>
        ))}
      </ul>
    </Disclosure>
  );
}

/** The preview (FR-mig-4): one row per kind, then what to heed, then what stays behind. */
export function ImportPreviewView({ p }: { p: ImportPreview }) {
  const t = useT();
  const again = Object.values(p.already).reduce((a, b) => a + b, 0);
  return (
    <div className="imp-body" data-testid="import-preview">
      {p.screen_end ? (
        <Note>{t("oldImport.screenEnd", { brain: p.screen_end })}</Note>
      ) : null}
      <div>
        <FieldRow label={t("oldImport.bots")}>
          {t("oldImport.botsValue", { n: p.bots })}
          {p.groups ? t("oldImport.groups", { n: p.groups }) : ""}
        </FieldRow>
        <FieldRow label={t("oldImport.threads")}>
          {t("oldImport.threadsValue", { n: p.threads, m: p.messages })}
        </FieldRow>
        <FieldRow label={t("oldImport.providers")}>
          {t("oldImport.providersValue", { n: p.providers, k: p.keys })}
        </FieldRow>
        <FieldRow label={t("oldImport.memories")}>
          {t("oldImport.memoriesValue", { n: p.memories })}
        </FieldRow>
        <FieldRow label={t("oldImport.skills")}>
          {t("oldImport.skillsValue", { n: p.skills })}
        </FieldRow>
        {p.vault ? (
          <FieldRow label={t("oldImport.secrets")}>
            {t("oldImport.secretsValue", { n: p.vault })}
          </FieldRow>
        ) : null}
        <FieldRow label={t("oldImport.pages")}>
          {t("oldImport.pagesValue", { n: p.pages })}
          {p.orphan_pages ? t("oldImport.orphans", { n: p.orphan_pages }) : ""}
        </FieldRow>
        <FieldRow label={t("oldImport.mcp")}>
          {t("oldImport.mcpValue", { n: p.mcp })}
        </FieldRow>
        {p.other.length ? (
          <FieldRow label={t("oldImport.other")}>
            {t("oldImport.otherValue", { list: otherList(t, p.other) })}
          </FieldRow>
        ) : null}
      </div>
      {again ? <Note>{t("oldImport.already", { n: again })}</Note> : null}
      {!p.key_found ? <Note>{t("oldImport.noKey")}</Note> : null}
      {p.key_found && p.keys_locked.length ? (
        <Note>
          {t("oldImport.keysLocked", { list: p.keys_locked.join("、") })}
        </Note>
      ) : null}
      <p className="sub">
        {t("oldImport.rules", { n: p.rules })}
        {p.chatgpt ? ` ${t("oldImport.chatgpt")}` : ""}
      </p>
      <Left left={p.skipped} />
      <p className="sub">{t("oldImport.previewNote")}</p>
    </div>
  );
}

/** What the person still has to do after an import. */
function todo(t: T, r: ImportReport): string[] {
  const out = r.keys_locked.map((k) => t("oldImport.todoKey", { service: k }));
  if (r.relogin) out.push(t("oldImport.todoRelogin"));
  if (r.rules > 0 || r.switches.length > 0) out.push(t("oldImport.todoRules"));
  return out;
}

const KINDS = [
  "bots",
  "threads",
  "messages",
  "providers",
  "keys",
  "memories",
  "skills",
  "secrets",
  "pages",
  "mcp",
  "other",
] as const;

/** The report (FR-mig-8): how many of each, the skills waiting, what to do. */
export function ImportReportView({
  r,
  onSkill,
}: {
  r: ImportReport;
  onSkill: (id: number) => void;
}) {
  const t = useT();
  const again = Object.values(r.already ?? {}).reduce((a, b) => a + b, 0);
  const lines = todo(t, r);
  const refused = [...r.skills_refused, ...r.secrets_refused];
  return (
    <div className="imp-body" data-testid="import-report">
      <h3 className="imp-h">{t("oldImport.made")}</h3>
      <div>
        {KINDS.filter((k) => r.counts[k]).map((k) => (
          <FieldRow key={k} label={t(`oldImport.made_${k}`)}>
            {r.counts[k]}
          </FieldRow>
        ))}
      </div>
      {again ? (
        <p className="sub">{t("oldImport.already", { n: again })}</p>
      ) : null}
      {r.reused.length ? (
        <p className="sub">
          {t("oldImport.reused", { list: r.reused.join("、") })}
        </p>
      ) : null}
      {r.skills_pending.map((s) => (
        <ListRow
          key={s.id}
          title={s.name}
          meta={[t("oldImport.skillWaits")]}
          actions={
            <Button onClick={() => onSkill(s.id)}>
              {t("oldImport.skillSee")}
            </Button>
          }
        />
      ))}
      <h3 className="imp-h">{t("oldImport.todo")}</h3>
      <ul className="imp-todo">
        {lines.length === 0 && refused.length === 0 ? (
          <li className="sub">{t("oldImport.todoNone")}</li>
        ) : null}
        {lines.map((l) => (
          <li key={l}>{l}</li>
        ))}
        {refused.map((x) => (
          <li key={x.name}>
            {x.name}: {t("oldImport.refused", { why: codedText(x.code) })}
          </li>
        ))}
      </ul>
      <Left left={r.left} />
    </div>
  );
}
