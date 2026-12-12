import {
  LayoutTemplate,
  MessageSquare,
  Pin,
  PinOff,
  Trash2,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import {
  type PageDetail,
  type PageSummary,
  pagesApi,
} from "../../lib/api/pages";
import { onServerEvent } from "../../lib/eventStream";
import { go } from "../../lib/router";
import { Button } from "../../ui/Button";
import { EmptyState } from "../../ui/EmptyState";
import { IconButton } from "../../ui/IconButton";
import { ListRow } from "../../ui/ListRow";
import { Page } from "../../ui/Page";
import { SearchField } from "../../ui/SearchField";
import { saving } from "../../ui/toastStore";
import { PageFrame } from "./PageFrame";
import "./pages.css";

function pageEventId(body: unknown): string | undefined {
  if (!body || typeof body !== "object") return undefined;
  const id = (body as Record<string, unknown>).page_id;
  return typeof id === "string" ? id : undefined;
}

function fmtDate(ms: number): string {
  return new Date(ms).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function PageViewer({ pageId }: { pageId: string }) {
  const t = useT();
  const [page, setPage] = useState<PageDetail | null>(null);
  const [missing, setMissing] = useState(false);

  const load = useCallback(() => {
    void pagesApi
      .get(pageId)
      .then((p) => {
        setMissing(false);
        setPage(p);
      })
      .catch(() => setMissing(true));
  }, [pageId]);

  useEffect(() => {
    load();
    return onServerEvent((e) => {
      if (e.kind === "page.changed" && pageEventId(e.body) === pageId) load();
    });
  }, [pageId, load]);

  if (missing) {
    return (
      <Page
        kind="list"
        title={t("pages.title")}
        back={{ label: t("pages.backToList"), href: "#/pages" }}
      >
        <EmptyState icon={LayoutTemplate} text={t("pages.notFound")} />
      </Page>
    );
  }
  if (!page) {
    return (
      <Page
        kind="full"
        title={t("common.loading")}
        back={{ label: t("pages.backToList"), href: "#/pages" }}
      >
        <div className="pages-detail" />
      </Page>
    );
  }

  const chatHref =
    page.bot_id && page.thread_id
      ? `#/chat/${page.bot_id}/${page.thread_id}`
      : undefined;

  return (
    <Page
      kind="full"
      title={page.title}
      back={{ label: t("pages.backToList"), href: "#/pages" }}
      actions={
        chatHref ? (
          <Button size="sm" onClick={() => go(chatHref)}>
            <MessageSquare size={14} />
            {t("pages.backToChat")}
          </Button>
        ) : undefined
      }
    >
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
                onClick={() => {
                  void saving(
                    () => pagesApi.remove(page.id).then(() => go("#/pages")),
                    t("pages.delete"),
                  );
                }}
              />
            </>
          }
        />
      </div>
    </Page>
  );
}

/** Library of all standalone interactive Pages (`#/pages` and `#/pages/<id>`). */
export function PagesPage({ pageId, bots }: { pageId?: string; bots: Bot[] }) {
  const t = useT();
  const [q, setQ] = useState("");
  const [items, setItems] = useState<PageSummary[]>([]);
  const [loaded, setLoaded] = useState(false);

  const load = useCallback(() => {
    void pagesApi
      .list({ q: q.trim() || undefined })
      .then((r) => {
        setItems(r.pages);
        setLoaded(true);
      })
      .catch(() => setLoaded(true));
  }, [q]);

  useEffect(() => {
    if (pageId) return;
    load();
    return onServerEvent((e) => {
      if (e.kind === "page.changed") load();
    });
  }, [pageId, load]);

  if (pageId) return <PageViewer pageId={pageId} />;

  const botName = (id: number | null) =>
    id === null ? undefined : bots.find((b) => b.id === id)?.name;

  return (
    <Page kind="list" title={t("pages.title")}>
      <div className="pages-toolbar">
        <SearchField value={q} onChange={setQ} label={t("pages.search")} />
      </div>
      {loaded && items.length === 0 ? (
        <EmptyState icon={LayoutTemplate} text={t("pages.empty")} />
      ) : (
        <div className="pages-list">
          {items.map((p) => {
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
                  <IconButton
                    icon={Trash2}
                    label={t("pages.delete")}
                    onClick={() => {
                      void saving(
                        () => pagesApi.remove(p.id).then(load),
                        t("pages.delete"),
                      );
                    }}
                  />
                }
              />
            );
          })}
        </div>
      )}
    </Page>
  );
}
