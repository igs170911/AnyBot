import { Download, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import { ApiError, api, type Bot, type SkillDetail } from "../../../lib/api";
import { go } from "../../../lib/router";
import { skillTitle } from "../../../lib/skillTitle";
import { ErrorNote } from "../../../ui/ErrorNote";
import { FieldRow } from "../../../ui/FieldRow";
import { Page } from "../../../ui/Page";
import { RowActions } from "../../../ui/RowActions";
import { Section } from "../../../ui/Section";
import { Skeleton } from "../../../ui/Skeleton";
import { StatusPill } from "../../../ui/StatusPill";
import { Tag } from "../../../ui/Tag";
import { Toggle } from "../../../ui/Toggle";
import { reasonOf, toast } from "../../../ui/toastStore";
import { deleteSkill } from "../../../ui/undoDelete";
import { FilesSection } from "./FilesSection";
import { MdSection } from "./MdSection";
import { rateText } from "./quality";
import { download } from "./SkillList";
import { sourceLabel } from "./source";
import { TrustSection } from "./TrustSection";
import { UsesSection } from "./UsesSection";
import { VersionsSection } from "./VersionsSection";

/** One skill: switch, who knows it, SKILL.md, files, versions, scripts, uses. */
export function SkillDetailPage({ id }: { id: number }) {
  const tr = useT();
  const [d, setD] = useState<SkillDetail | null>(null);
  const [bots, setBots] = useState<Bot[]>([]);
  const [error, setError] = useState("");

  const reload = useCallback(async () => {
    try {
      setD(await api.skill(id));
      setError("");
    } catch (e) {
      setError(
        e instanceof ApiError ? e.message : t("skills.detail.loadFailed"),
      );
    }
  }, [id]);
  useEffect(() => {
    void reload();
    api
      .bots()
      .then(setBots)
      .catch(() => undefined);
  }, [reload]);

  const back = { label: tr("skills.detail.back"), href: "#/manage/skills" };
  if (!d)
    return (
      <Page kind="settings" back={back}>
        {error ? (
          <ErrorNote text={error} retry={() => void reload()} />
        ) : (
          <Skeleton rows={4} />
        )}
      </Page>
    );
  const s = d.skill;
  const toggle = async (on: boolean) => {
    try {
      await api.setSkillEnabled(id, on);
      await reload();
    } catch (e) {
      toast.failed(reasonOf(e));
    }
  };
  const toggleSlash = async (visible: boolean) => {
    try {
      await api.setSkillSlash(id, visible);
      await reload();
    } catch (e) {
      toast.failed(reasonOf(e));
    }
  };
  return (
    <Page
      kind="settings"
      title={skillTitle(s)}
      back={back}
      actions={
        <RowActions
          items={[
            {
              icon: Download,
              label: tr("skills.detail.export"),
              onSelect: () => download(id),
            },
            {
              icon: Trash2,
              label: tr("skills.detail.delete"),
              danger: true,
              onSelect: () =>
                void deleteSkill(s, {
                  gone: () => go("#/manage/skills"),
                  back: () => go(`#/manage/skills/${id}`),
                }),
            },
          ]}
        />
      }
    >
      <Section title={tr("skills.detail.basics")}>
        <FieldRow label={tr("skills.detail.description")}>
          <span className="sk-plain sk-text">{s.description}</span>
        </FieldRow>
        <FieldRow label={tr("skills.detail.on")}>
          <span className="sk-caption">{tr("skills.detail.onHint")}</span>
          <Toggle
            label={tr(s.enabled ? "skills.mine.on" : "skills.mine.off", {
              name: s.name,
            })}
            on={s.enabled}
            onChange={(on) => void toggle(on)}
          />
        </FieldRow>
        <FieldRow label={tr("skills.detail.slash")}>
          <span className="sk-caption">
            {tr(
              s.manual
                ? "skills.detail.slashManualHint"
                : "skills.detail.slashHint",
            )}
          </span>
          <Toggle
            label={tr("skills.detail.slashToggle", { name: s.name })}
            on={s.manual ? true : (s.slash_visible ?? true)}
            disabled={s.manual}
            onChange={(v) => void toggleSlash(v)}
          />
        </FieldRow>
        <FieldRow label={tr("skills.detail.from")}>
          <Tag>{sourceLabel(s.source)}</Tag>
          <Tag>{tr("skills.list.version", { n: s.version })}</Tag>
        </FieldRow>
        {s.stats ? (
          <FieldRow label={tr("skills.quality.label")}>
            <span className="sk-plain">
              {rateText(s.stats) || tr("skills.quality.none")}
            </span>
            {s.stats.current_ok + s.stats.current_failed > 0 ? (
              <span className="sk-caption">
                {tr("skills.quality.current", {
                  ok: s.stats.current_ok,
                  failed: s.stats.current_failed,
                })}
              </span>
            ) : null}
            {s.stats.needs_attention ? (
              <StatusPill status="wait">
                {tr("skills.quality.needsAttention", {
                  n: s.stats.fail_streak,
                })}
              </StatusPill>
            ) : null}
          </FieldRow>
        ) : null}
        <FieldRow label={tr("skills.detail.bots")}>
          <span className="sk-plain">
            {d.bots.length > 0
              ? d.bots.map((b) => b.name).join(tr("common.comma"))
              : tr("skills.detail.noBots")}
          </span>
        </FieldRow>
      </Section>
      <MdSection key={s.version} id={id} onSaved={reload} />
      <FilesSection id={id} files={d.files} />
      <TrustSection d={d} onChanged={reload} />
      <VersionsSection d={d} onChanged={reload} />
      <UsesSection uses={d.uses} bots={bots} />
    </Page>
  );
}
