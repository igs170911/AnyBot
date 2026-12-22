import {
  Copy,
  ExternalLink,
  Pencil,
  Play,
  Plus,
  Trash2,
  Workflow,
} from "lucide-react";
import { useEffect, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { flowRunsApi, type RunState } from "../../lib/api/flowRuns";
import { type Flow, flowsApi, type TriggerKind } from "../../lib/api/flows";
import { go } from "../../lib/router";
import { AutomationTabs } from "../../ui/AutomationTabs";
import { Button } from "../../ui/Button";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { FilterBar } from "../../ui/FilterBar";
import { ListRow } from "../../ui/ListRow";
import { Page } from "../../ui/Page";
import { RowActions } from "../../ui/RowActions";
import { RowButton } from "../../ui/RowButton";
import { SearchField } from "../../ui/SearchField";
import { Section } from "../../ui/Section";
import { Segmented } from "../../ui/Segmented";
import { Select } from "../../ui/Select";
import { type Status, StatusPill } from "../../ui/StatusPill";
import { reasonOf, saving, toast } from "../../ui/toastStore";
import { DeleteDialog, RenameDialog } from "./FlowDialogs";
import { FlowPager } from "./FlowPager";
import { FlowsFrame } from "./FlowsFrame";
import {
  botIdsOf,
  groupFlowsByBot,
  stepCountOf,
  triggerOf,
} from "./flowSummary";
import { triggerName } from "./triggers";
import { OVERVIEW_PAGE_SIZE, useFlowsOverview } from "./useFlowsOverview";

const RUN_PILL: Record<RunState, Status> = {
  queued: "wait",
  running: "running",
  waiting: "wait",
  done: "ok",
  failed: "error",
  stopped: "untested",
  interrupted: "error",
};

type ViewMode = "grouped" | "list";
type TriggerFilter = "all" | TriggerKind;

/**
 * Workflow overview and management page (`#/automation`): Bot category chips,
 * search and trigger filters, grouped-by-Bot or flat list, row actions, and
 * pagination. Clicking any workflow opens its canvas (`#/automation/:id`).
 */
export function FlowsOverview({
  bots,
  onCreate,
  onCopy,
}: {
  bots: Bot[];
  onCreate: () => void;
  onCopy: (f: Flow) => void;
}) {
  const t = useT();
  const [botFilter, setBotFilter] = useState<string>("all");
  const [trigger, setTrigger] = useState<TriggerFilter>("all");
  const [q, setQ] = useState("");
  const [view, setView] = useState<ViewMode>("grouped");
  const [page, setPage] = useState(1);
  const [renaming, setRenaming] = useState<Flow | null>(null);
  const [deleting, setDeleting] = useState<Flow | null>(null);

  const { data, failed, reload } = useFlowsOverview({
    bot_id: botFilter,
    q,
    trigger,
    page,
    page_size: OVERVIEW_PAGE_SIZE,
  });

  // Step back a page if deletions leave the current page out of range.
  useEffect(() => {
    if (!data) return;
    const pages = Math.max(
      1,
      Math.ceil(data.total / Math.max(1, data.page_size)),
    );
    if (page > pages) setPage(pages);
  }, [data, page]);

  const problem = failed ? (
    <ErrorNote text={t("flows.loadFailed")} retry={reload} />
  ) : null;
  if (data === null) return <FlowsFrame>{problem}</FlowsFrame>;

  // Whole-site empty state keeps the centred empty view under the shared header.
  if (data.all_total === 0) {
    return (
      <FlowsFrame full>
        <div className="fl-empty">
          <EmptyState
            icon={Workflow}
            text={t("flows.empty")}
            action={<Button onClick={onCreate}>{t("flows.new")}</Button>}
          />
        </div>
      </FlowsFrame>
    );
  }

  const botById = new Map(bots.map((b) => [b.id, b]));
  const botChips = bots.filter(
    (b) =>
      (data.bot_counts[String(b.id)] ?? 0) > 0 || botFilter === String(b.id),
  );
  const showUnassigned = data.unassigned_count > 0 || botFilter === "none";
  const allMatchedCount =
    Object.values(data.bot_counts).reduce((a, b) => a + b, 0) +
    data.unassigned_count;
  const totalForAllChip =
    q.trim() || trigger !== "all" ? allMatchedCount : data.all_total;

  const setBot = (next: string) => {
    setBotFilter(next);
    setPage(1);
  };
  const setTrig = (next: TriggerFilter) => {
    setTrigger(next);
    setPage(1);
  };
  const setQuery = (next: string) => {
    setQ(next);
    setPage(1);
  };
  const clearFilters = () => {
    setBotFilter("all");
    setTrigger("all");
    setQ("");
    setPage(1);
  };

  const runFlow = (f: Flow) => {
    flowRunsApi
      .runFlow(f.id)
      .then(() => reload())
      .catch((e: unknown) => toast.failed(reasonOf(e)));
  };

  const saveRename = async (f: Flow, name: string) => {
    setRenaming(null);
    const ok = await saving(() => flowsApi.saveFlow(f.id, name, f.graph));
    if (ok) reload();
  };

  const confirmDelete = (f: Flow) => {
    setDeleting(null);
    flowsApi
      .deleteFlow(f.id)
      .then(() => {
        reload();
        toast.undoable(t("flows.deleted", { name: f.name }), () => {
          flowsApi
            .restoreFlow(f.id)
            .then(() => reload())
            .catch(() => toast.failed(t("flows.restoreFailed")));
        });
      })
      .catch(() => toast.failed(t("flows.deleteFailed")));
  };

  const renderRow = (f: Flow) => {
    const ids = botIdsOf(f);
    const primary = ids.length ? botById.get(ids[0]) : undefined;
    const names = ids
      .map((id) => botById.get(id)?.name)
      .filter((n): n is string => Boolean(n));
    const botLabel =
      names.length > 0
        ? names.join(t("flows.overview.botJoin"))
        : t("flows.overview.unassigned");
    const trig = triggerName(triggerOf(f));
    const trigLabel = f.schedule_paused
      ? `${trig} · ${t("flows.overview.paused")}`
      : trig;
    const state = f.last_run_state;
    return (
      <ListRow
        key={f.id}
        lead={
          primary?.face ? (
            <BotFace face={primary.face} scale={2} title={primary.name} />
          ) : undefined
        }
        icon={primary?.face ? undefined : Workflow}
        title={f.name}
        href={`#/automation/${f.id}`}
        meta={[botLabel, trigLabel, t("flows.steps", { n: stepCountOf(f) })]}
        status={
          state ? (
            <StatusPill status={RUN_PILL[state]}>
              {t(`flows.state.${state}`)}
            </StatusPill>
          ) : undefined
        }
        actions={
          <RowActions
            primary={{
              icon: Play,
              label: t("flows.run"),
              onClick: () => runFlow(f),
            }}
            items={[
              {
                icon: ExternalLink,
                label: t("flows.overview.openCanvas"),
                onSelect: () => go(`#/automation/${f.id}`),
              },
              {
                icon: Pencil,
                label: t("flows.rename"),
                onSelect: () => setRenaming(f),
              },
              {
                icon: Copy,
                label: t("flows.copy"),
                onSelect: () => onCopy(f),
              },
              {
                icon: Trash2,
                label: t("flows.delete"),
                danger: true,
                onSelect: () => setDeleting(f),
              },
            ]}
          />
        }
      />
    );
  };

  const useGroups = view === "grouped" && botFilter === "all";
  const groups = useGroups ? groupFlowsByBot(data.flows, bots) : [];

  return (
    <Page
      kind="list"
      title={t("schedule.title")}
      tabs={<AutomationTabs value="flows" />}
      actions={
        <Button variant="primary" onClick={onCreate}>
          <Plus size={16} aria-hidden="true" />
          {t("flows.new")}
        </Button>
      }
    >
      <nav
        className="fl-bot-tabs"
        aria-label={t("flows.overview.botFilterLabel")}
      >
        <RowButton
          className={`fl-bot-chip${botFilter === "all" ? " active" : ""}`}
          aria-pressed={botFilter === "all"}
          onClick={() => setBot("all")}
        >
          <span>{t("flows.overview.allBots")}</span>
          <span className="fl-chip-count">{totalForAllChip}</span>
        </RowButton>
        {botChips.map((b) => {
          const active = botFilter === String(b.id);
          return (
            <RowButton
              key={b.id}
              className={`fl-bot-chip${active ? " active" : ""}`}
              aria-pressed={active}
              onClick={() => setBot(String(b.id))}
            >
              {b.face ? (
                <BotFace face={b.face} scale={1} title={b.name} />
              ) : null}
              <span>{b.name}</span>
              <span className="fl-chip-count">
                {data.bot_counts[String(b.id)] ?? 0}
              </span>
            </RowButton>
          );
        })}
        {showUnassigned ? (
          <RowButton
            className={`fl-bot-chip${botFilter === "none" ? " active" : ""}`}
            aria-pressed={botFilter === "none"}
            onClick={() => setBot("none")}
          >
            <span>{t("flows.overview.unassigned")}</span>
            <span className="fl-chip-count">{data.unassigned_count}</span>
          </RowButton>
        ) : null}
      </nav>

      <FilterBar
        selects={
          <Select
            label={t("flows.overview.triggerLabel")}
            value={trigger}
            onChange={(v) => setTrig(v as TriggerFilter)}
            options={[
              { value: "all", label: t("flows.overview.triggerAll") },
              { value: "schedule", label: t("flows.scheduled") },
              { value: "manual", label: t("flows.manual") },
              { value: "webhook", label: t("flows.webhook") },
            ]}
          />
        }
        search={
          <SearchField
            label={t("flows.overview.searchLabel")}
            placeholder={t("flows.overview.searchPlaceholder")}
            value={q}
            onChange={setQuery}
          />
        }
        tools={
          botFilter === "all" ? (
            <Segmented<ViewMode>
              label={t("flows.overview.viewLabel")}
              value={view}
              onChange={setView}
              options={[
                { value: "grouped", label: t("flows.overview.viewGrouped") },
                { value: "list", label: t("flows.overview.viewList") },
              ]}
            />
          ) : undefined
        }
      />

      {problem}
      {data.flows.length === 0 ? (
        <EmptyState
          icon={Workflow}
          text={t("flows.overview.noMatch")}
          action={
            <Button onClick={clearFilters}>
              {t("flows.overview.clearFilters")}
            </Button>
          }
        />
      ) : useGroups ? (
        <div className="fl-groups">
          {groups.map((g) => (
            <Section
              key={g.key}
              title={g.bot ? g.bot.name : t("flows.overview.unassigned")}
              hint={t("flows.overview.groupCount", { n: g.flows.length })}
            >
              {g.flows.map(renderRow)}
            </Section>
          ))}
        </div>
      ) : (
        <Section
          title={t("flows.title")}
          hint={t("flows.overview.groupCount", { n: data.total })}
        >
          {data.flows.map(renderRow)}
        </Section>
      )}

      <FlowPager
        page={data.page}
        pageSize={data.page_size}
        total={data.total}
        onChange={setPage}
      />

      {renaming ? (
        <RenameDialog
          name={renaming.name}
          close={() => setRenaming(null)}
          save={(name) => void saveRename(renaming, name)}
        />
      ) : null}
      {deleting ? (
        <DeleteDialog
          name={deleting.name}
          close={() => setDeleting(null)}
          confirm={() => confirmDelete(deleting)}
        />
      ) : null}
    </Page>
  );
}
