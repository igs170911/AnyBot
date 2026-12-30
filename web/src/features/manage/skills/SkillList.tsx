import { Download, Pencil, Plus, Puzzle, Trash2, Undo2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { t, useT } from "../../../i18n";
import { ApiError, api, type SkillInfo } from "../../../lib/api";
import { go } from "../../../lib/router";
import { skillSays, skillTitle } from "../../../lib/skillTitle";
import { Button } from "../../../ui/Button";
import { EmptyState } from "../../../ui/EmptyState";
import { ErrorNote } from "../../../ui/ErrorNote";
import { FilterBar } from "../../../ui/FilterBar";
import { ListRow } from "../../../ui/ListRow";
import { Page } from "../../../ui/Page";
import { RowActions } from "../../../ui/RowActions";
import { SearchField } from "../../../ui/SearchField";
import { Section } from "../../../ui/Section";
import { Select } from "../../../ui/Select";
import { Skeleton } from "../../../ui/Skeleton";
import { StatusPill } from "../../../ui/StatusPill";
import { Tag } from "../../../ui/Tag";
import { Toggle } from "../../../ui/Toggle";
import { reasonOf, toast } from "../../../ui/toastStore";
import { deleteSkill } from "../../../ui/undoDelete";
import { McpSection } from "./McpSection";
import { rateText } from "./quality";
import { sourceLabel } from "./source";

/** Leave the page with the zip of a skill (the server answers as a download). */
export function download(id: number) {
  window.location.assign(`/api/skills/${id}/export`);
}

function matches(s: SkillInfo, q: string, source: string): boolean {
  if (source !== "all" && s.source !== source) return false;
  const text =
    `${skillTitle(s)} ${s.name} ${skillSays(s)} ${s.description}`.toLowerCase();
  return text.includes(q.trim().toLowerCase());
}

const SOURCES = [
  "builtin",
  "market",
  "github",
  "upload",
  "bot",
  "manual",
] as const;

export function SkillList() {
  const tr = useT();
  const [list, setList] = useState<SkillInfo[] | null>(null);
  const [gone, setGone] = useState<SkillInfo[]>([]);
  const [error, setError] = useState("");
  const [q, setQ] = useState("");
  const [source, setSource] = useState("all");

  const reload = useCallback(async () => {
    try {
      setList(await api.skills());
      setGone(await api.skills(true));
      setError("");
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("skills.list.loadFailed"));
    }
  }, []);
  useEffect(() => {
    void reload();
  }, [reload]);

  const shown = useMemo(
    () => (list ?? []).filter((s) => matches(s, q, source)),
    [list, q, source],
  );
  // the search narrows the recently deleted ones too
  const goneShown = useMemo(
    () => gone.filter((s) => matches(s, q, source)),
    [gone, q, source],
  );
  const options = [
    { value: "all", label: tr("skills.list.allSources") },
    ...SOURCES.filter((s) => (list ?? []).some((x) => x.source === s)).map(
      (s) => ({ value: s as string, label: sourceLabel(s) }),
    ),
  ];

  const toggle = async (s: SkillInfo, on: boolean) => {
    try {
      await api.setSkillEnabled(s.id, on);
      await reload();
    } catch (e) {
      toast.failed(reasonOf(e));
    }
  };

  return (
    <Page
      title={tr("manage.skills")}
      actions={
        <Button onClick={() => go("#/manage/skills/add")}>
          <Plus size={16} aria-hidden="true" />
          {tr("skills.list.add")}
        </Button>
      }
    >
      <FilterBar
        selects={
          <Select
            label={tr("skills.list.source")}
            value={source}
            options={options}
            onChange={setSource}
          />
        }
        search={
          <SearchField
            label={tr("skills.list.search")}
            value={q}
            onChange={setQ}
          />
        }
      />
      {error ? <ErrorNote text={error} retry={() => void reload()} /> : null}
      {!list && !error ? <Skeleton rows={4} /> : null}
      {list && list.length === 0 ? (
        <EmptyState
          icon={Puzzle}
          text={tr("skills.list.empty")}
          action={
            <Button onClick={() => go("#/manage/skills/add")}>
              {tr("skills.list.add")}
            </Button>
          }
        />
      ) : null}
      {list && list.length > 0 && shown.length === 0 ? (
        <EmptyState icon={Puzzle} text={tr("skills.list.noMatch")} />
      ) : null}
      {shown.length > 0 ? (
        <Section title={tr("skills.list.joined", { n: shown.length })}>
          {shown.map((s) => (
            <ListRow
              key={s.id}
              icon={Puzzle}
              title={skillTitle(s)}
              href={`#/manage/skills/${s.id}`}
              meta={[
                skillSays(s),
                skillTitle(s) !== s.name && s.name,
                tr("skills.list.version", { n: s.version }),
                s.uses > 0
                  ? tr("skills.list.uses", { n: s.uses })
                  : tr("skills.list.unused"),
                rateText(s.stats),
                s.scripts > 0 && tr("skills.list.scripts", { n: s.scripts }),
              ]}
              status={
                <>
                  {s.stats?.needs_attention && (
                    <StatusPill status="wait">
                      {tr("skills.quality.needsAttention", {
                        n: s.stats.fail_streak,
                      })}
                    </StatusPill>
                  )}
                  {s.manual && <Tag>{tr("skills.list.manual")}</Tag>}
                  {s.slash_visible === false && (
                    <Tag>{tr("skills.list.backgroundOnly")}</Tag>
                  )}
                  <Tag>{sourceLabel(s.source)}</Tag>
                </>
              }
              actions={
                <RowActions
                  toggle={
                    <Toggle
                      label={tr(
                        s.enabled ? "skills.mine.on" : "skills.mine.off",
                        {
                          name: s.name,
                        },
                      )}
                      on={s.enabled}
                      onChange={(on) => void toggle(s, on)}
                    />
                  }
                  primary={{
                    icon: Pencil,
                    label: tr("skills.list.edit"),
                    onClick: () => go(`#/manage/skills/${s.id}`),
                  }}
                  items={[
                    {
                      icon: Download,
                      label: tr("skills.list.export"),
                      onSelect: () => download(s.id),
                    },
                    {
                      icon: Trash2,
                      label: tr("skills.list.delete"),
                      danger: true,
                      onSelect: () =>
                        void deleteSkill(s, {
                          gone: () => void reload(),
                          back: () => void reload(),
                        }),
                    },
                  ]}
                />
              }
            />
          ))}
        </Section>
      ) : null}
      {goneShown.length > 0 ? (
        <Section title={tr("skills.list.deleted")}>
          {goneShown.map((s) => (
            <ListRow
              key={s.id}
              icon={Puzzle}
              title={s.name}
              meta={[tr("skills.list.deletedMeta")]}
              actions={
                <RowActions
                  primary={{
                    icon: Undo2,
                    label: tr("skills.list.restore"),
                    onClick: () =>
                      void api
                        .undeleteSkill(s.id)
                        .then(reload)
                        .catch((e: unknown) => toast.failed(reasonOf(e))),
                  }}
                />
              }
            />
          ))}
        </Section>
      ) : null}
      <McpSection />
    </Page>
  );
}
