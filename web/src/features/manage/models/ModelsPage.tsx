import {
  ChevronDown,
  ChevronRight,
  Cpu,
  Plus,
  SquareTerminal,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { ApiError, api, type Locality, type Provider } from "../../../lib/api";
import { onServerEvent } from "../../../lib/eventStream";
import { AddServiceDialog } from "./AddServiceDialog";
import { planSummary } from "./plan";
import { ServicePanel } from "./ServicePanel";
import "./models.css";

const LOCALITY: Record<Locality, string> = {
  local: "本機",
  lan: "區網",
  cloud: "雲端",
};

function host(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

function Status({ p }: { p: Provider }) {
  if (p.mode === "agent" && p.test_state) {
    const text = {
      ok: "可以用",
      login: "沒登入",
      missing: "沒安裝",
      error: "出錯了",
    }[p.test_state];
    return (
      <span className="status">
        <i className={p.test_state === "ok" ? "dot ok" : "dot bad"} />
        {text}
      </span>
    );
  }
  if (p.last_test_ok === null) return <span className="status">還沒測試</span>;
  if (p.last_test_ok)
    return (
      <span className="status">
        <i className="dot ok" />
        {p.model_count} 個模型
      </span>
    );
  return (
    <span className="status">
      <i className="dot bad" />
      連不上
    </span>
  );
}

export function ModelsPage() {
  const [list, setList] = useState<Provider[] | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const [adding, setAdding] = useState(false);
  const [error, setError] = useState("");

  const reload = useCallback(async () => {
    try {
      setList(await api.providers());
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "讀不到服務清單");
    }
  }, []);

  useEffect(() => {
    void reload();
  }, [reload]);

  // another tab's chat may report a new allowance
  useEffect(
    () =>
      onServerEvent((e) => {
        if (e.kind === "provider.plan") void reload();
      }),
    [reload],
  );

  return (
    <>
      <div className="page-head">
        <button type="button" className="btn" onClick={() => setAdding(true)}>
          <Plus size={16} />
          加服務
        </button>
      </div>
      {error && <p className="msg bad">{error}</p>}
      {list?.length === 0 && <div className="empty">還沒有服務</div>}
      {list && list.length > 0 && (
        <ul className="services">
          {list.map((p) => (
            <li key={p.id}>
              <button
                type="button"
                className="service-row"
                aria-expanded={open === p.id}
                onClick={() => setOpen(open === p.id ? null : p.id)}
              >
                {p.mode === "agent" ? (
                  <SquareTerminal size={18} />
                ) : (
                  <Cpu size={18} />
                )}
                <b>{p.name}</b>
                <span className="meta">
                  {LOCALITY[p.locality]} ·{" "}
                  {p.mode === "agent" ? "訂閱" : host(p.base_url)}
                  {planSummary(p) && ` · ${planSummary(p)}`}
                </span>
                <Status p={p} />
                {open === p.id ? (
                  <ChevronDown size={16} />
                ) : (
                  <ChevronRight size={16} />
                )}
              </button>
              {open === p.id && <ServicePanel p={p} onChanged={reload} />}
            </li>
          ))}
        </ul>
      )}
      {adding && (
        <AddServiceDialog
          onClose={() => setAdding(false)}
          onAdded={() => {
            setAdding(false);
            void reload();
          }}
        />
      )}
    </>
  );
}
