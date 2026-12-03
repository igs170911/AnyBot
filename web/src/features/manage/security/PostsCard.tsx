import { Send } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useT } from "../../../i18n";
import { api, type Bot } from "../../../lib/api";
import {
  type BrowserPost,
  browserApi,
  type PostQuery,
} from "../../../lib/browserApi";
import { onServerEvent } from "../../../lib/eventStream";
import { EmptyState } from "../../../ui/EmptyState";
import { ErrorNote } from "../../../ui/ErrorNote";
import { FilterBar } from "../../../ui/FilterBar";
import { ListRow } from "../../../ui/ListRow";
import { SearchField } from "../../../ui/SearchField";
import { Section } from "../../../ui/Section";
import { Segmented } from "../../../ui/Segmented";
import { Select } from "../../../ui/Select";
import { ago, dateText } from "./secrets";

const DAY_MS = 24 * 3600 * 1000;

type Span = "any" | "today" | "week" | "month";

/** The time the log is read from for a span (the start of today, or 7 or 30 days back). */
export function spanFrom(
  span: Span,
  now: number = Date.now(),
): number | undefined {
  if (span === "any") return undefined;
  if (span === "week") return now - 7 * DAY_MS;
  if (span === "month") return now - 30 * DAY_MS;
  const d = new Date(now);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
}

/** 管理 › 安全 › 發文紀錄: what the browser sent, by Bot, site and date (FR-br-22). */
export function PostsCard() {
  const t = useT();
  const [bots, setBots] = useState<Bot[]>([]);
  const [bot, setBot] = useState("all");
  const [site, setSite] = useState("");
  const [span, setSpan] = useState<Span>("any");
  const [posts, setPosts] = useState<BrowserPost[] | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    api
      .bots()
      .then(setBots)
      .catch(() => undefined);
  }, []);
  const load = useCallback(() => {
    const q: PostQuery = {
      bot: bot === "all" ? undefined : Number(bot),
      site: site.trim(),
      from: spanFrom(span),
    };
    browserApi
      .posts(q)
      .then((p) => {
        setPosts(p);
        setFailed(false);
      })
      .catch(() => setFailed(true));
  }, [bot, site, span]);
  useEffect(() => {
    load();
    // a post just written (the log is kept in the activity events of the profile)
    return onServerEvent((e) => e.kind === "tool.finished" && load());
  }, [load]);
  const nameOf = (id: number) => bots.find((b) => b.id === id)?.name ?? "";
  return (
    <Section title={t("security.posts.title")}>
      <FilterBar
        selects={
          <>
            <Select
              label={t("security.posts.bot")}
              value={bot}
              options={[
                { value: "all", label: t("security.posts.allBots") },
                ...bots.map((b) => ({ value: String(b.id), label: b.name })),
              ]}
              onChange={setBot}
            />
            <Segmented<Span>
              label={t("security.posts.span")}
              value={span}
              onChange={setSpan}
              options={[
                { value: "any", label: t("tasks.filter.anyDate") },
                { value: "today", label: t("tasks.filter.today") },
                { value: "week", label: t("tasks.filter.week") },
                { value: "month", label: t("tasks.filter.month") },
              ]}
            />
          </>
        }
        search={
          <SearchField
            label={t("security.posts.site")}
            value={site}
            onChange={setSite}
          />
        }
      />
      {failed ? (
        <ErrorNote text={t("security.posts.loadFailed")} retry={load} />
      ) : null}
      {posts && posts.length === 0 ? (
        <EmptyState icon={Send} text={t("security.posts.none")} />
      ) : null}
      {posts?.map((p) => (
        <ListRow
          key={p.id}
          icon={Send}
          title={p.site}
          href={p.sent_url || p.post_url}
          meta={[nameOf(p.bot_id), p.text, ago(p.created_ms)]}
          time={dateText(p.created_ms)}
        />
      ))}
    </Section>
  );
}
