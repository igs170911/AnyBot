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
import { Select } from "../../../ui/Select";
import { TextField } from "../../../ui/TextField";
import { ago, dateText } from "./secrets";

const DAY_MS = 24 * 3600 * 1000;

/** Local midnight of a `YYYY-MM-DD` the date field gave; `undefined` when empty. */
function dayStart(value: string): number | undefined {
  if (!value) return undefined;
  const [y, m, d] = value.split("-").map(Number);
  return new Date(y ?? 1970, (m ?? 1) - 1, d ?? 1).getTime();
}

/** 管理 › 安全 › 發文紀錄: what the browser sent, by Bot, site and date (FR-br-22). */
export function PostsCard() {
  const t = useT();
  const [bots, setBots] = useState<Bot[]>([]);
  const [bot, setBot] = useState("all");
  const [site, setSite] = useState("");
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [posts, setPosts] = useState<BrowserPost[] | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    api
      .bots()
      .then(setBots)
      .catch(() => undefined);
  }, []);
  const load = useCallback(() => {
    const end = dayStart(to);
    const q: PostQuery = {
      bot: bot === "all" ? undefined : Number(bot),
      site: site.trim(),
      from: dayStart(from),
      // the whole last day is included
      to: end === undefined ? undefined : end + DAY_MS,
    };
    browserApi
      .posts(q)
      .then((p) => {
        setPosts(p);
        setFailed(false);
      })
      .catch(() => setFailed(true));
  }, [bot, site, from, to]);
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
            <TextField
              type="date"
              aria-label={t("security.posts.from")}
              value={from}
              onChange={(e) => setFrom(e.target.value)}
            />
            <TextField
              type="date"
              aria-label={t("security.posts.to")}
              value={to}
              onChange={(e) => setTo(e.target.value)}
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
