import { Plus, X } from "lucide-react";
import { Fragment, useEffect, useState } from "react";
import {
  ApiError,
  api,
  type BotModelRef,
  type BotModels,
  type Provider,
} from "../../../lib/api";
import { sendsTo } from "../../../lib/destination";
import { Segmented } from "../../../ui/Segmented";

const THINKING = [
  { value: "auto", label: "自動" },
  { value: "fast", label: "快速" },
  { value: "balanced", label: "平衡" },
  { value: "deep", label: "深入" },
];

const MANUAL = "__manual";

const pack = (provider_id: number, model: string) => `${provider_id}|${model}`;

function unpack(v: string, thinking: string): BotModelRef | null {
  const at = v.indexOf("|");
  if (at < 0) return null;
  return {
    provider_id: Number(v.slice(0, at)),
    model: v.slice(at + 1),
    thinking,
  };
}

function Picker({
  label,
  providers,
  value,
  onPick,
}: {
  label: string;
  providers: Provider[];
  value: BotModelRef | null;
  onPick: (v: string) => void;
}) {
  const current = value ? pack(value.provider_id, value.model) : "";
  const known = providers.some(
    (p) => p.id === value?.provider_id && p.models.includes(value.model),
  );
  return (
    <select
      aria-label={label}
      value={current}
      onChange={(e) => onPick(e.target.value)}
    >
      <option value="">未設定</option>
      {value && !known && <option value={current}>{value.model}</option>}
      {providers.flatMap((p) =>
        p.models.map((m) => (
          <option key={pack(p.id, m)} value={pack(p.id, m)}>
            {m}・{p.name}
          </option>
        )),
      )}
      {providers.length > 0 && <option value={MANUAL}>手動輸入…</option>}
    </select>
  );
}

/** Where a chosen model's conversation goes, in one sentence. */
function Destination({
  providers,
  value,
}: {
  providers: Provider[];
  value: BotModelRef | null;
}) {
  const p = providers.find((x) => x.id === value?.provider_id);
  return p ? <p className="sub sends-to">{sendsTo(p)}</p> : null;
}

/** Type a model name for a service that gave no list (or not the right one). */
function ManualRow({
  providers,
  onUse,
  onCancel,
}: {
  providers: Provider[];
  onUse: (provider_id: number, model: string) => void;
  onCancel: () => void;
}) {
  const first =
    providers.find((p) => p.models.length === 0 || p.last_test_ok === false) ??
    providers[0];
  const [provider, setProvider] = useState(first?.id ?? 0);
  const [name, setName] = useState("");
  return (
    <div className="line manual">
      <span>手動輸入</span>
      <span className="manual-fields">
        <select
          aria-label="服務"
          value={provider}
          onChange={(e) => setProvider(Number(e.target.value))}
        >
          {providers.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </select>
        <input
          aria-label="模型名稱"
          value={name}
          placeholder="模型名稱"
          onChange={(e) => setName(e.target.value)}
        />
        <button
          type="button"
          className="btn primary"
          disabled={!name.trim() || !provider}
          onClick={() => onUse(provider, name.trim())}
        >
          用這個
        </button>
        <button
          type="button"
          className="icon-btn"
          aria-label="取消手動輸入"
          onClick={onCancel}
        >
          <X size={15} />
        </button>
      </span>
    </div>
  );
}

export function ModelCard({ id, initial }: { id: number; initial: BotModels }) {
  const [models, setModels] = useState(initial);
  const [providers, setProviders] = useState<Provider[]>([]);
  const [error, setError] = useState("");
  /** Which picker is asking for a typed name: the main one or a fallback's rank. */
  const [typing, setTyping] = useState<"main" | number | null>(null);

  useEffect(() => {
    api
      .providers()
      .then(setProviders)
      .catch(() => setError("讀不到服務清單"));
  }, []);

  async function save(next: BotModels) {
    const before = models;
    setModels(next);
    setError("");
    try {
      setModels(await api.setBotModels(id, next));
    } catch (e) {
      setModels(before);
      setError(e instanceof ApiError ? e.message : "存不起來");
    }
  }

  const thinking = models.main?.thinking ?? "auto";
  const ranked = models.fallbacks.map((f, rank) => ({ f, rank }));

  function pickMain(v: string) {
    if (v === MANUAL) return setTyping("main");
    const main = unpack(v, thinking);
    void save({ main, fallbacks: main ? models.fallbacks : [] });
  }
  function pickFallback(rank: number, v: string) {
    if (v === MANUAL) return setTyping(rank);
    const m = unpack(v, thinking);
    if (!m) return;
    const fallbacks = models.fallbacks.map((f, j) => (j === rank ? m : f));
    void save({ ...models, fallbacks });
  }
  function applyTyped(provider_id: number, model: string) {
    const at = typing;
    setTyping(null);
    if (at === "main") return pickMain(pack(provider_id, model));
    if (at !== null) pickFallback(at, pack(provider_id, model));
  }
  function addFallback() {
    const first = providers.find((p) => p.models.length > 0);
    const model = first?.models[0];
    if (!first || !model) return;
    const f = { provider_id: first.id, model, thinking };
    void save({ ...models, fallbacks: [...models.fallbacks, f] });
  }
  function setThinking(t: string) {
    if (!models.main) return;
    void save({
      main: { ...models.main, thinking: t },
      fallbacks: models.fallbacks.map((f) => ({ ...f, thinking: t })),
    });
  }

  return (
    <section className="card">
      <h3>模型</h3>
      {providers.length === 0 && <p className="sub">先到「模型」加一個服務</p>}
      <div className="line">
        <span>模型</span>
        <Picker
          label="模型"
          providers={providers}
          value={models.main}
          onPick={pickMain}
        />
      </div>
      <Destination providers={providers} value={models.main} />
      {typing === "main" && (
        <ManualRow
          providers={providers}
          onUse={applyTyped}
          onCancel={() => setTyping(null)}
        />
      )}
      <div className="line">
        <span>思考</span>
        <Segmented
          label="思考"
          value={thinking}
          options={THINKING}
          onChange={setThinking}
        />
      </div>
      {ranked.map(({ f, rank }) => (
        <Fragment key={rank}>
          <div className="line">
            <span>備援 {rank + 1}</span>
            <span className="val">
              <Picker
                label={`備援 ${rank + 1}`}
                providers={providers}
                value={f}
                onPick={(v) => pickFallback(rank, v)}
              />
              <button
                type="button"
                className="icon-btn"
                aria-label={`移除備援 ${rank + 1}`}
                onClick={() =>
                  void save({
                    ...models,
                    fallbacks: models.fallbacks.filter((_, j) => j !== rank),
                  })
                }
              >
                <X size={15} />
              </button>
            </span>
          </div>
          <Destination providers={providers} value={f} />
          {typing === rank && (
            <ManualRow
              providers={providers}
              onUse={applyTyped}
              onCancel={() => setTyping(null)}
            />
          )}
        </Fragment>
      ))}
      {models.main && models.fallbacks.length < 3 && (
        <button type="button" className="btn" onClick={addFallback}>
          <Plus size={15} />
          加備援
        </button>
      )}
      {error && <p className="msg bad">{error}</p>}
    </section>
  );
}
