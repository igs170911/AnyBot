import { Search as SearchIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { api, type Bot, type SearchHit } from "../../lib/api";
import { isEscape } from "../../lib/ime";
import { go, useRoute } from "../../lib/router";
import { Segmented } from "../../ui/Segmented";
import { usePlacement } from "../../ui/usePlacement";
import "./threads.css";
import { IconButton } from "../../ui/IconButton";
import { RowButton } from "../../ui/RowButton";
import { SearchField } from "../../ui/SearchField";

const WAIT_MS = 250;

/** The search box at the top of the rail; results open the message in its thread. */
export function Search({ bots, close }: { bots: Bot[]; close: () => void }) {
  const t = useT();
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<SearchHit[] | null>(null);
  const [error, setError] = useState("");
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const pop = usePlacement(open, button, { align: "start", scroll: false });
  const route = useRoute();
  const here = route.page === "chat" ? route.bot : undefined;
  const [scope, setScope] = useState<"bot" | "all">("bot");
  // with no Bot open there is no "this Bot": everything is searched
  const only = scope === "bot" ? here : undefined;

  useEffect(() => {
    const text = q.trim();
    if (text === "") {
      setHits(null);
      return;
    }
    let alive = true;
    const timer = window.setTimeout(() => {
      api
        .search(text, only)
        .then((r) => {
          if (!alive) return;
          setHits(r);
          setError("");
        })
        .catch((e) => alive && setError(e instanceof Error ? e.message : ""));
    }, WAIT_MS);
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [q, only]);

  const name = (id: number) => bots.find((b) => b.id === id)?.name ?? "";
  const shut = () => {
    setQ("");
    setOpen(false);
  };
  return (
    <div className="search">
      <IconButton
        ref={button}
        aria-expanded={open}
        onClick={() => (open ? shut() : setOpen(true))}
        icon={SearchIcon}
        label={t("threads.search.button")}
      />
      {open ? (
        <div className="search-panel" ref={pop}>
          <SearchField
            label={t("threads.search.label")}
            placeholder={t("threads.search.placeholder")}
            ref={(el) => el?.focus()}
            value={q}
            onChange={setQ}
            onKeyDown={(e) => {
              if (isEscape(e)) shut();
            }}
          />
          {here !== undefined ? (
            <Segmented
              label={t("threads.search.scope")}
              value={scope}
              options={[
                { value: "bot", label: t("threads.search.thisBot") },
                { value: "all", label: t("threads.search.allBots") },
              ]}
              onChange={setScope}
            />
          ) : null}
          {hits !== null || error ? (
            <ul
              className="search-results"
              aria-label={t("threads.search.results")}
            >
              {error ? <li className="error">{error}</li> : null}
              {hits?.length === 0 ? (
                <li className="sub empty-hit">{t("threads.search.none")}</li>
              ) : null}
              {hits?.map((h) => (
                <li key={`${h.kind}-${h.thread_id}-${h.seq}`}>
                  <RowButton
                    className="hit"
                    onClick={() => {
                      shut();
                      close();
                      go(
                        `#/chat/${h.bot_id}/${h.thread_id}${h.seq === null ? "" : `/${h.seq}`}`,
                      );
                    }}
                  >
                    <span className="hit-where">
                      {name(h.bot_id)}
                      {h.thread_title ? ` · ${h.thread_title}` : ""}
                    </span>
                    <span className="hit-text">
                      {h.kind === "title"
                        ? t("threads.search.titleMatch")
                        : h.snippet}
                    </span>
                  </RowButton>
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
