import { Check, ChevronsUpDown, Search, Settings } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { BotModelRef, Provider } from "../lib/api";
import { LOCALITY } from "../lib/destination";
import { BrandLogo } from "./BrandLogo";
import { usePlacement } from "./usePlacement";
import "./picker.css";

type Choice =
  | { kind: "model"; p: Provider; model: string }
  | { kind: "manual" };

/** The groups and rows the search leaves, flattened for the arrow keys. */
function choices(providers: Provider[], q: string): Choice[] {
  const needle = q.trim().toLowerCase();
  const out: Choice[] = [];
  for (const p of providers) {
    const byService = p.name.toLowerCase().includes(needle);
    for (const model of p.models) {
      if (byService || model.toLowerCase().includes(needle))
        out.push({ kind: "model", p, model });
    }
  }
  if (!needle) out.push({ kind: "manual" });
  return out;
}

/** A button that shows the chosen service and model, and opens a searchable list. */
export function ModelPicker({
  label,
  providers,
  value,
  compact = false,
  onPick,
  onManual,
}: {
  label: string;
  providers: Provider[];
  value: BotModelRef | null;
  compact?: boolean;
  onPick: (provider_id: number, model: string) => void;
  onManual: () => void;
}) {
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const [active, setActive] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  // the list scrolls inside the popover, so the search box and footer stay put
  const pop = usePlacement(open, box, {
    align: compact ? "start" : "end",
    scroll: false,
  });
  const list = useMemo(() => choices(providers, q), [providers, q]);
  const current = providers.find((p) => p.id === value?.provider_id);

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (!(e.target instanceof Node && box.current?.contains(e.target)))
        setOpen(false);
    };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);

  function choose(c: Choice | undefined) {
    if (!c) return;
    setOpen(false);
    if (c.kind === "manual") return onManual();
    onPick(c.p.id, c.model);
  }

  function key(e: React.KeyboardEvent) {
    if (e.key === "Escape") {
      // only the list closes, not a panel around it
      e.stopPropagation();
      setOpen(false);
    } else if (e.key === "ArrowDown")
      setActive((a) => Math.min(a + 1, list.length - 1));
    else if (e.key === "ArrowUp") setActive((a) => Math.max(a - 1, 0));
    else if (e.key === "Enter") choose(list[active]);
    else return;
    e.preventDefault();
  }

  return (
    <div className={compact ? "picker compact" : "picker"} ref={box}>
      <button
        type="button"
        className={open ? "picker-btn open" : "picker-btn"}
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => {
          setOpen(!open);
          setQ("");
          setActive(0);
        }}
      >
        <BrandLogo size={compact ? 24 : 30} provider={current} />
        <span className="picker-text">
          <b>{current?.name ?? "未設定"}</b>
          <span className="mono">{value?.model ?? ""}</span>
        </span>
        <ChevronsUpDown size={16} className="chev" />
      </button>
      {open && (
        <div className="pop" ref={pop}>
          <label className="pop-search">
            <Search size={15} />
            <input
              // the search box takes the keys the moment the list opens
              ref={(el) => el?.focus()}
              aria-label="找模型或服務"
              onKeyDown={key}
              placeholder="找模型或服務"
              value={q}
              onChange={(e) => {
                setQ(e.target.value);
                setActive(0);
              }}
            />
          </label>
          <div className="pop-list" role="listbox" aria-label={label}>
            {providers.map((p) => {
              const rows = list.filter(
                (c) => c.kind === "model" && c.p.id === p.id,
              );
              if (rows.length === 0) return null;
              return (
                <div key={p.id}>
                  <div className="pop-grp">
                    <BrandLogo size={28} provider={p} />
                    <b>{p.name}</b>
                    <span>
                      {LOCALITY[p.locality]} ·{" "}
                      {p.mode === "agent" ? "訂閱" : "API"}
                    </span>
                  </div>
                  {rows.map((c) => {
                    if (c.kind !== "model") return null;
                    const at = list.indexOf(c);
                    const on =
                      value?.provider_id === p.id && value.model === c.model;
                    return (
                      <button
                        type="button"
                        key={c.model}
                        role="option"
                        aria-selected={on}
                        className={`pop-opt${on ? " on" : ""}${at === active ? " act" : ""}`}
                        onMouseEnter={() => setActive(at)}
                        onClick={() => choose(c)}
                      >
                        {c.model}
                        {on && <small>目前</small>}
                        {on && <Check size={15} />}
                      </button>
                    );
                  })}
                </div>
              );
            })}
            {list.length === 0 && <p className="pop-none">沒有符合的</p>}
            {list.at(-1)?.kind === "manual" && (
              <button
                type="button"
                role="option"
                aria-selected={false}
                className={`pop-opt manual${list.length - 1 === active ? " act" : ""}`}
                onMouseEnter={() => setActive(list.length - 1)}
                onClick={() => choose({ kind: "manual" })}
              >
                手動輸入…
              </button>
            )}
          </div>
          <a className="pop-foot" href="#/manage/models">
            <Settings size={13} />
            沒有想要的？到「管理 › 模型」加服務
          </a>
        </div>
      )}
    </div>
  );
}
