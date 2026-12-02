import { Search as SearchIcon, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api, type Bot, type SearchHit } from "../../lib/api";
import { go, useRoute } from "../../lib/router";
import { Segmented } from "../../ui/Segmented";
import { usePlacement } from "../../ui/usePlacement";
import "./threads.css";

const WAIT_MS = 250;

/** The search box at the top of the rail; results open the message in its thread. */
export function Search({ bots, close }: { bots: Bot[]; close: () => void }) {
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
      <button
        type="button"
        className="icon-btn"
        ref={button}
        aria-label="搜尋"
        aria-expanded={open}
        onClick={() => (open ? shut() : setOpen(true))}
      >
        <SearchIcon size={18} />
      </button>
      {open ? (
        <div className="search-panel" ref={pop}>
          <label className="search-box">
            <SearchIcon size={15} />
            <input
              type="search"
              aria-label="搜尋對話"
              placeholder="搜尋"
              ref={(el) => el?.focus()}
              value={q}
              onChange={(e) => setQ(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape") shut();
              }}
            />
            {q ? (
              <button
                type="button"
                aria-label="清除搜尋"
                className="search-clear"
                onClick={() => setQ("")}
              >
                <X size={14} />
              </button>
            ) : null}
          </label>
          {here !== undefined ? (
            <Segmented
              label="搜尋範圍"
              value={scope}
              options={[
                { value: "bot", label: "這個 Bot" },
                { value: "all", label: "全部 Bot" },
              ]}
              onChange={setScope}
            />
          ) : null}
          {hits !== null || error ? (
            <ul className="search-results" aria-label="搜尋結果">
              {error ? <li className="error">{error}</li> : null}
              {hits?.length === 0 ? (
                <li className="sub empty-hit">沒有找到</li>
              ) : null}
              {hits?.map((h) => (
                <li key={`${h.kind}-${h.thread_id}-${h.seq}`}>
                  <button
                    type="button"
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
                      {h.kind === "title" ? "對話名字相符" : h.snippet}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
