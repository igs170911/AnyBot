import { Cloud, Cpu, Plus, X } from "lucide-react";
import { Fragment, useEffect, useState } from "react";
import {
  api,
  type BotModelRef,
  type BotModels,
  type Provider,
} from "../lib/api";
import { sendsTo } from "../lib/destination";
import { Button } from "./Button";
import { ModelPicker } from "./ModelPicker";
import { Segmented } from "./Segmented";
import { saving } from "./toastStore";

const THINKING = [
  { value: "auto", label: "自動" },
  { value: "fast", label: "快速" },
  { value: "balanced", label: "平衡" },
  { value: "deep", label: "深入" },
];

/** Where a chosen model's conversation goes, in one sentence. */
function Destination({
  providers,
  value,
}: {
  providers: Provider[];
  value: BotModelRef | null;
}) {
  const p = providers.find((x) => x.id === value?.provider_id);
  if (!p) return null;
  const Where = p.locality === "cloud" ? Cloud : Cpu;
  return (
    <p className="sub sends-to">
      <Where size={13} />
      {sendsTo(p)}
    </p>
  );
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
        <Button
          variant="primary"
          disabled={!name.trim() || !provider}
          onClick={() => onUse(provider, name.trim())}
        >
          用這個
        </Button>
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

const THINKING_NAME: Record<string, string> = Object.fromEntries(
  THINKING.map((t) => [t.value, t.label]),
);

/**
 * The model section of a Bot. `drawer` is the short form in the chat's Bot
 * settings panel: the main model and its thinking level, with no backups.
 */
export function ModelCard({
  id,
  initial,
  drawer = false,
}: {
  id: number;
  initial: BotModels;
  drawer?: boolean;
}) {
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

  async function save(next: BotModels, what?: string) {
    const before = models;
    setModels(next);
    const saved = await saving(() => api.setBotModels(id, next), what);
    setModels(saved ?? before);
  }

  const thinking = models.main?.thinking ?? "auto";
  const ranked = models.fallbacks.map((f, rank) => ({ f, rank }));

  function pickMain(provider_id: number, model: string) {
    const main = { provider_id, model, thinking };
    const name = providers.find((p) => p.id === provider_id)?.name ?? model;
    void save({ main, fallbacks: models.fallbacks }, `模型改成 ${name}`);
  }
  function pickFallback(rank: number, provider_id: number, model: string) {
    const m = { provider_id, model, thinking };
    const fallbacks = models.fallbacks.map((f, j) => (j === rank ? m : f));
    void save({ ...models, fallbacks });
  }
  function applyTyped(provider_id: number, model: string) {
    const at = typing;
    setTyping(null);
    if (at === "main") return pickMain(provider_id, model);
    if (at !== null) pickFallback(at, provider_id, model);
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
    void save(
      {
        main: { ...models.main, thinking: t },
        fallbacks: models.fallbacks.map((f) => ({ ...f, thinking: t })),
      },
      `思考改成 ${THINKING_NAME[t] ?? t}`,
    );
  }

  if (drawer)
    return (
      <div className="model-drawer">
        {providers.length === 0 && (
          <p className="sub">先到「模型」加一個服務</p>
        )}
        <ModelPicker
          label="主要模型"
          providers={providers}
          value={models.main}
          onPick={pickMain}
          onManual={() => setTyping("main")}
        />
        {typing === "main" && (
          <ManualRow
            providers={providers}
            onUse={applyTyped}
            onCancel={() => setTyping(null)}
          />
        )}
        <div className="model-think">
          <span className="model-cap">思考</span>
          <Segmented
            label="思考"
            value={thinking}
            options={THINKING}
            onChange={setThinking}
          />
        </div>
        {error && <p className="msg bad">{error}</p>}
      </div>
    );

  return (
    <section className="card model-card">
      <h3>模型</h3>
      {providers.length === 0 && <p className="sub">先到「模型」加一個服務</p>}
      <div className="model-row">
        <div className="model-lab">
          <span>主要模型</span>
          <Destination providers={providers} value={models.main} />
        </div>
        <ModelPicker
          label="主要模型"
          providers={providers}
          value={models.main}
          onPick={pickMain}
          onManual={() => setTyping("main")}
        />
      </div>
      {typing === "main" && (
        <ManualRow
          providers={providers}
          onUse={applyTyped}
          onCancel={() => setTyping(null)}
        />
      )}
      <div className="model-sub">
        <span className="model-cap">思考</span>
        <Segmented
          label="思考"
          value={thinking}
          options={THINKING}
          onChange={setThinking}
        />
      </div>
      {(ranked.length > 0 || models.main) && (
        <div className="model-sub">
          <span className="model-cap">備援</span>
          {ranked.map(({ f, rank }) => (
            <Fragment key={rank}>
              <div className="backup">
                <i className="n">{rank + 1}</i>
                <ModelPicker
                  label={`備援 ${rank + 1}`}
                  providers={providers}
                  value={f}
                  compact
                  onPick={(pid, m) => pickFallback(rank, pid, m)}
                  onManual={() => setTyping(rank)}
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
              </div>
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
            <Button onClick={addFallback}>
              <Plus size={15} />
              加備援
            </Button>
          )}
          <p className="sub">主要的不能用時，依序換下一個。</p>
        </div>
      )}
      {error && <p className="msg bad">{error}</p>}
    </section>
  );
}
