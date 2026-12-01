import { Search as SearchIcon, X } from "lucide-react";
import { useEffect, useState } from "react";
import { api, type Bot, type SearchHit } from "../../lib/api";
import { go } from "../../lib/router";
import "./threads.css";

const WAIT_MS = 250;

/** The search box at the top of the rail; results open the message in its thread. */
export function Search({ bots, close }: { bots: Bot[]; close: () => void }) {
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<SearchHit[] | null>(null);
  const [error, setError] = useState("");
  const [open, setOpen] = useState(false);

  useEffect(() => {
    const text = q.trim();
    if (text === "") {
      setHits(null);
      return;
    }
    let alive = true;
    const timer = window.setTimeout(() => {
      api
        .search(text)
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
  }, [q]);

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
        aria-label="搜尋"
        aria-expanded={open}
        onClick={() => (open ? shut() : setOpen(true))}
      >
        <SearchIcon size={18} />
      </button>
      {open ? (
        <div className="search-panel">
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
          {hits !== null || error ? (
            <ul className="search-results" aria-label="搜尋結果">
              {error ? <li className="error">{error}</li> : null}
              {hits?.length === 0 ? (
                <li className="sub empty-hit">沒有找到</li>
              ) : null}
              {hits?.map((h) => (
                <li key={`${h.thread_id}-${h.seq}`}>
                  <button
                    type="button"
                    className="hit"
                    onClick={() => {
                      shut();
                      close();
                      go(`#/chat/${h.bot_id}/${h.thread_id}/${h.seq}`);
                    }}
                  >
                    <span className="hit-where">
                      {name(h.bot_id)}
                      {h.thread_title ? ` · ${h.thread_title}` : ""}
                    </span>
                    <span className="hit-text">{h.snippet}</span>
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
