import { ExternalLink, LayoutTemplate, Pin, PinOff } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { api } from "../../lib/api";
import {
  type PageDetail,
  type PageSummary,
  pagesApi,
} from "../../lib/api/pages";
import { freshId, onServerEvent } from "../../lib/eventStream";
import {
  closePageDrawer,
  openPageDrawer,
  usePageDrawer,
} from "../../lib/pageDrawerStore";
import { go } from "../../lib/router";
import { Drawer } from "../../ui/Drawer";
import { EmptyState } from "../../ui/EmptyState";
import { IconButton } from "../../ui/IconButton";
import { Select } from "../../ui/Select";
import { saving } from "../../ui/toastStore";
import { PageFrame } from "./PageFrame";

function pageEventBody(body: unknown): {
  page_id?: string;
  deleted?: boolean;
} {
  if (!body || typeof body !== "object") return {};
  const b = body as Record<string, unknown>;
  return {
    page_id: typeof b.page_id === "string" ? b.page_id : undefined,
    deleted: b.deleted === true,
  };
}

/**
 * Wide drawer beside the chat that displays interactive Pages.
 * Automatically opens when the Bot saves a page in this conversation.
 */
export function PageDrawer({
  threadId,
  botId,
}: {
  threadId?: number;
  botId: number;
}) {
  const t = useT();
  const { open: visible, pageId, botId: owner } = usePageDrawer();
  const open = visible && owner === botId;
  const query = useRef(0);
  const selection = useRef(0);
  const [list, setList] = useState<PageSummary[]>([]);
  const [loaded, setDetail] = useState<PageDetail | null>(null);

  const loadList = useCallback(() => {
    const request = ++query.current;
    void pagesApi
      .list({ bot: botId, limit: 30 })
      .then((r) => {
        if (request === query.current) setList(r.pages);
      })
      .catch(() => undefined);
  }, [botId]);

  const activeId = pageId ?? list[0]?.id ?? null;

  const detail =
    loaded?.id === activeId && loaded.bot_id === botId ? loaded : null;
  const loadDetail = useCallback((id: string | null) => {
    const request = ++selection.current;
    if (!id) {
      setDetail(null);
      return;
    }
    void pagesApi
      .get(id)
      .then((page) => {
        if (request === selection.current) setDetail(page);
      })
      .catch(() => {
        if (request === selection.current) setDetail(null);
      });
  }, []);

  useEffect(() => {
    if (open) loadList();
  }, [open, loadList]);

  useEffect(() => {
    loadDetail(open ? activeId : null);
  }, [open, activeId, loadDetail]);

  // Auto-open beside the chat whenever the Bot creates or updates a page in this thread.
  useEffect(() => {
    if (threadId === undefined) return;
    return onServerEvent((e) => {
      if (e.kind !== "page.changed") return;
      const { page_id: pid, deleted } = pageEventBody(e.body);
      if (e.thread_id === threadId && !deleted && pid) {
        openPageDrawer(botId, pid);
        if (open) loadList();
        if (open && pid === activeId) loadDetail(pid);
      } else if (open) {
        loadList();
        if (pid === activeId) loadDetail(deleted ? null : pid);
      }
    });
  }, [botId, threadId, open, activeId, loadList, loadDetail]);

  if (!open) return null;

  const switcher =
    list.length > 1 ? (
      <Select
        label={t("pages.pickPage")}
        value={activeId ?? ""}
        options={list.map((p) => ({
          value: p.id,
          label: `${p.title} (${t("pages.version", { v: p.version })})`,
        }))}
        onChange={(id) => openPageDrawer(botId, id)}
      />
    ) : undefined;

  const sendToChat = (text: string) => {
    if (threadId === undefined) return;
    const id = freshId();
    void saving(() => api.sendMessage(threadId, id, text, "now"));
  };

  return (
    <Drawer
      title={detail ? detail.title : t("pages.title")}
      size="wide"
      tools={switcher}
      onClose={closePageDrawer}
    >
      {detail ? (
        <PageFrame
          page={detail}
          onSend={sendToChat}
          onRestore={(v) => {
            void saving(
              () => pagesApi.restoreVersion(detail.id, v).then(setDetail),
              t("pages.restore"),
            );
          }}
          extraTools={
            <>
              <IconButton
                icon={detail.pinned ? PinOff : Pin}
                label={t(detail.pinned ? "pages.unpin" : "pages.pin")}
                onClick={() => {
                  void saving(
                    () =>
                      pagesApi
                        .update(detail.id, { pinned: !detail.pinned })
                        .then(setDetail),
                    t(detail.pinned ? "pages.unpin" : "pages.pin"),
                  );
                }}
              />
              <IconButton
                icon={ExternalLink}
                label={t("pages.openFull")}
                onClick={() => {
                  closePageDrawer();
                  go(
                    `#/pages/${encodeURIComponent(detail.id)}/chat/${botId}${threadId ? `/${threadId}` : ""}`,
                  );
                }}
              />
            </>
          }
        />
      ) : (
        <EmptyState icon={LayoutTemplate} text={t("pages.drawerEmpty")} />
      )}
    </Drawer>
  );
}
