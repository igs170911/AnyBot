import { Plus, X } from "lucide-react";
import { useEffect, useState } from "react";
import {
  ApiError,
  api,
  type BotModelRef,
  type BotModels,
  type Provider,
} from "../../../lib/api";
import { Segmented } from "../../../ui/Segmented";

const THINKING = [
  { value: "auto", label: "自動" },
  { value: "fast", label: "快速" },
  { value: "balanced", label: "平衡" },
  { value: "deep", label: "深入" },
];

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
    </select>
  );
}

export function ModelCard({ id, initial }: { id: number; initial: BotModels }) {
  const [models, setModels] = useState(initial);
  const [providers, setProviders] = useState<Provider[]>([]);
  const [error, setError] = useState("");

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
    const main = unpack(v, thinking);
    void save({ main, fallbacks: main ? models.fallbacks : [] });
  }
  function pickFallback(rank: number, v: string) {
    const m = unpack(v, thinking);
    if (!m) return;
    const fallbacks = models.fallbacks.map((f, j) => (j === rank ? m : f));
    void save({ ...models, fallbacks });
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
        <div key={rank} className="line">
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
