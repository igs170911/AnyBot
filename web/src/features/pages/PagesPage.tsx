import { LayoutTemplate, Pin, PinOff, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { getLang, useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import {
  type PageDetail,
  type PageSummary,
  pagesApi,
} from "../../lib/api/pages";
import { onServerEvent } from "../../lib/eventStream";
import { ApiError } from "../../lib/request";
import { go } from "../../lib/router";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { FilterBar } from "../../ui/FilterBar";
import { IconButton } from "../../ui/IconButton";
import { ListRow } from "../../ui/ListRow";
import { Page } from "../../ui/Page";
import { RowActions } from "../../ui/RowActions";
import { SearchField } from "../../ui/SearchField";
import { Select } from "../../ui/Select";
import { Skeleton } from "../../ui/Skeleton";
import { saving } from "../../ui/toastStore";
import { PageDeleteDialog } from "./PageDeleteDialog";
import { PageFrame } from "./PageFrame";
import "./pages.css";

type Scope = "all" | "pinned";

function pageEventId(body: unknown): string | undefined {
  if (!body || typeof body !== "object") return undefined;
  const id = (body as Record<string, unknown>).page_id;
  return typeof id === "string" ? id : undefined;
}

function fmtDate(ms: number): string {
  return new Date(ms).toLocaleDateString(getLang(), {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function PageViewer({
  pageId,
  returnChat,
}: {
  pageId: string;
  returnChat?: string;
}) {
  const t = useT();
  const [page, setPage] = useState<PageDetail | null>(null);
  const [missing, setMissing] = useState(false);
  const [failed, setFailed] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const back = returnChat
    ? { label: t("pages.backToChat"), href: returnChat }
    : { label: t("pages.backToList"), href: "#/pages" };

  const load = useCallback(() => {
    setFailed(false);
    void pagesApi
      .get(pageId)
      .then((p) => {
        setMissing(false);
        setFailed(false);
        setPage(p);
      })
      .catch((err: unknown) => {
        if (err instanceof ApiError && err.status === 404) {
          setMissing(true);
        } else {
          setFailed(true);
        }
      });
  }, [pageId]);

  useEffect(() => {
    load();
    return onServerEvent((e) => {
      if (e.kind === "page.changed" && pageEventId(e.body) === pageId) load();
    });
  }, [pageId, load]);

  if (missing) {
    return (
      <Page kind="list" title={t("pages.title")} back={back}>
        <EmptyState icon={LayoutTemplate} text={t("pages.notFound")} />
      </Page>
    );
  }
  if (failed && !page) {
    return (
      <Page kind="list" title={t("pages.title")} back={back}>
        <ErrorNote text={t("pages.loadFailed")} retry={load} />
      </Page>
    );
  }
  if (!page) {
    return (
      <Page kind="full" title={t("common.loading")} back={back}>
        <div className="pages-detail">
          <Skeleton rows={4} />
        </div>
      </Page>
    );
  }

  const remove = () => {
    setDeleting(true);
    void saving(
      () => pagesApi.remove(page.id).then(() => go(back.href)),
      t("pages.delete"),
    ).finally(() => {
      setDeleting(false);
      setConfirmDelete(false);
    });
  };

  return (
    <Page kind="full" title={page.title} back={back}>
      <div className="pages-detail">
        <PageFrame
          page={page}
          onRestore={(v) => {
            void saving(
              () => pagesApi.restoreVersion(page.id, v).then(setPage),
              t("pages.restore"),
            );
          }}
          extraTools={
            <>
              <IconButton
                icon={page.pinned ? PinOff : Pin}
                label={t(page.pinned ? "pages.unpin" : "pages.pin")}
                onClick={() => {
                  void saving(
                    () =>
                      pagesApi
                        .update(page.id, { pinned: !page.pinned })
                        .then(setPage),
                    t(page.pinned ? "pages.unpin" : "pages.pin"),
                  );
                }}
              />
              <IconButton
                icon={Trash2}
                label={t("pages.delete")}
                onClick={() => setConfirmDelete(true)}
              />
            </>
          }
        />
      </div>
      {confirmDelete ? (
        <PageDeleteDialog
          title={page.title}
          busy={deleting}
          onClose={() => setConfirmDelete(false)}
          onConfirm={remove}
        />
      ) : null}
    </Page>
  );
}

/** Library of all standalone interactive Pages (`#/pages` and `#/pages/<id>`). */
export function PagesPage({
  pageId,
  bots,
  returnChat,
}: {
  pageId?: string;
  bots: Bot[];
  returnChat?: string;
}) {
  const t = useT();
  const [q, setQ] = useState("");
  const [botFilter, setBotFilter] = useState("");
  const [scope, setScope] = useState<Scope>("all");
  const [items, setItems] = useState<PageSummary[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [pendingDelete, setPendingDelete] = useState<PageSummary | null>(null);
  const [deleting, setDeleting] = useState(false);

  const load = useCallback(() => {
    setFailed(false);
    void pagesApi
      .list({
        bot: botFilter ? Number(botFilter) : undefined,
        q: q.trim() || undefined,
      })
      .then((r) => {
        setItems(r.pages);
        setFailed(false);
      })
      .catch(() => setFailed(true));
  }, [botFilter, q]);

  useEffect(() => {
    if (pageId) return;
    load();
    return onServerEvent((e) => {
      if (e.kind === "page.changed") load();
    });
  }, [pageId, load]);

  if (pageId)
    return <PageViewer key={pageId} pageId={pageId} returnChat={returnChat} />;

  const activeBots = bots.filter((b) => !b.deleted);
  const botName = (id: number | null) =>
    id === null ? undefined : bots.find((b) => b.id === id)?.name;
  const visible = (items ?? []).filter((p) => scope === "all" || p.pinned);
  const filtered = Boolean(q.trim() || botFilter || scope !== "all");

  const confirmRemove = () => {
    if (!pendingDelete) return;
    const id = pendingDelete.id;
    setDeleting(true);
    void saving(
      () =>
        pagesApi.remove(id).then(() => {
          setPendingDelete(null);
          load();
        }),
      t("pages.delete"),
    ).finally(() => setDeleting(false));
  };

  return (
    <Page kind="list" title={t("pages.title")}>
      <FilterBar
        selects={
          <>
            {activeBots.length > 0 ? (
              <Select
                label={t("pages.filterBot")}
                value={botFilter}
                options={[
                  { value: "", label: t("pages.allBots") },
                  ...activeBots.map((b) => ({
                    value: String(b.id),
                    label: b.name,
                  })),
                ]}
                onChange={setBotFilter}
              />
            ) : null}
            <Select<Scope>
              label={t("pages.filterScope")}
              value={scope}
              options={[
                { value: "all", label: t("pages.scopeAll") },
                { value: "pinned", label: t("pages.scopePinned") },
              ]}
              onChange={setScope}
            />
          </>
        }
        search={
          <SearchField value={q} onChange={setQ} label={t("pages.search")} />
        }
      />
      {failed ? <ErrorNote text={t("pages.loadFailed")} retry={load} /> : null}
      {!failed && items === null ? <Skeleton rows={4} /> : null}
      {!failed && items !== null && visible.length === 0 ? (
        <EmptyState
          icon={LayoutTemplate}
          text={t(filtered ? "pages.emptyFiltered" : "pages.empty")}
        />
      ) : null}
      {visible.length > 0 ? (
        <div className="pages-list">
          {visible.map((p) => {
            const meta = [
              p.summary || undefined,
              botName(p.bot_id),
              t("pages.version", { v: p.version }),
              fmtDate(p.updated_ms),
            ].filter((x): x is string => Boolean(x));
            return (
              <ListRow
                key={p.id}
                icon={p.pinned ? Pin : LayoutTemplate}
                title={p.title}
                meta={meta}
                href={`#/pages/${p.id}`}
                actions={
                  <RowActions
                    primary={{
                      icon: p.pinned ? PinOff : Pin,
                      label: t(p.pinned ? "pages.unpin" : "pages.pin"),
                      onClick: () => {
                        void saving(
                          () =>
                            pagesApi
                              .update(p.id, { pinned: !p.pinned })
                              .then(load),
                          t(p.pinned ? "pages.unpin" : "pages.pin"),
                        );
                      },
                    }}
                    items={[
                      {
                        icon: Trash2,
                        label: t("pages.delete"),
                        danger: true,
                        onSelect: () => setPendingDelete(p),
                      },
                    ]}
                  />
                }
              />
            );
          })}
        </div>
      ) : null}
      {pendingDelete ? (
        <PageDeleteDialog
          title={pendingDelete.title}
          busy={deleting}
          onClose={() => setPendingDelete(null)}
          onConfirm={confirmRemove}
        />
      ) : null}
    </Page>
  );
}
