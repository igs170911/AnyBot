import { Cloud, Cpu, Plus, X } from "lucide-react";
import { Fragment, useEffect, useState } from "react";
import { t as tr, useT } from "../i18n";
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
import "./line.css";

const THINKING = (): { value: string; label: string }[] => [
  { value: "auto", label: tr("ui.model.thinkAuto") },
  { value: "fast", label: tr("ui.model.thinkFast") },
  { value: "balanced", label: tr("ui.model.thinkBalanced") },
  { value: "deep", label: tr("ui.model.thinkDeep") },
];

/** Where a chosen model's conversation goes, in one sentence. */
function Destination({
  providers,
  value,
}: {
  providers: Provider[];
  value: BotModelRef | null;
}) {
  useT();
  const p = providers.find((x) => x.id === value?.provider_id);
  if (!p) return null;
  const Where = p.locality === "cloud" ? Cloud : Cpu;
  return (
    <p className="sub sends-to">
      <Where size={13} className="sends-icon" />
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
  const t = useT();
  const [provider, setProvider] = useState(first?.id ?? 0);
  const [name, setName] = useState("");
  return (
    <div className="line manual">
      <span>{t("ui.model.manual")}</span>
      <span className="manual-fields">
        <select
          aria-label={t("ui.model.service")}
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
          aria-label={t("ui.model.name")}
          value={name}
          placeholder={t("ui.model.name")}
          onChange={(e) => setName(e.target.value)}
        />
        <Button
          variant="primary"
          disabled={!name.trim() || !provider}
          onClick={() => onUse(provider, name.trim())}
        >
          {t("ui.model.useThis")}
        </Button>
        <button
          type="button"
          className="icon-btn"
          aria-label={t("ui.model.cancelManual")}
          onClick={onCancel}
        >
          <X size={15} />
        </button>
      </span>
    </div>
  );
}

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
  const t = useT();
  const [models, setModels] = useState(initial);
  const [providers, setProviders] = useState<Provider[]>([]);
  const [error, setError] = useState("");
  /** Which picker is asking for a typed name: the main one or a fallback's rank. */
  const [typing, setTyping] = useState<"main" | number | null>(null);

  // the Bot was read again (a change put back): show what it now has
  useEffect(() => setModels(initial), [initial]);

  useEffect(() => {
    api
      .providers()
      .then(setProviders)
      .catch(() => setError(tr("ui.model.loadFailed")));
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
    void save(
      { main, fallbacks: models.fallbacks },
      t("ui.model.changedTo", { name }),
    );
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
  function setThinking(level: string) {
    const names = Object.fromEntries(THINKING().map((o) => [o.value, o.label]));
    if (!models.main) return;
    void save(
      {
        main: { ...models.main, thinking: level },
        fallbacks: models.fallbacks.map((f) => ({ ...f, thinking: level })),
      },
      t("ui.model.thinkingChanged", { name: names[level] ?? level }),
    );
  }

  if (drawer)
    return (
      <div className="model-drawer">
        {providers.length === 0 && (
          <p className="sub">{t("ui.model.addFirst")}</p>
        )}
        <ModelPicker
          label={t("ui.model.main")}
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
          <span className="model-cap">{t("ui.model.thinking")}</span>
          <Segmented
            label={t("ui.model.thinking")}
            value={thinking}
            options={THINKING()}
            onChange={setThinking}
          />
        </div>
        {error && <p className="msg bad">{error}</p>}
      </div>
    );

  return (
    <section className="card model-card">
      <h3>{t("ui.model.title")}</h3>
      {providers.length === 0 && (
        <p className="sub">{t("ui.model.addFirst")}</p>
      )}
      <div className="model-row">
        <div className="model-lab">
          <span>{t("ui.model.main")}</span>
          <Destination providers={providers} value={models.main} />
        </div>
        <ModelPicker
          label={t("ui.model.main")}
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
      <div className="model-row">
        <div className="model-lab">
          <span>{t("ui.model.thinking")}</span>
        </div>
        <Segmented
          label={t("ui.model.thinking")}
          value={thinking}
          options={THINKING()}
          onChange={setThinking}
        />
      </div>
      {(ranked.length > 0 || models.main) && (
        <div className="model-sub">
          <div className="model-row">
            <div className="model-lab">
              <span>{t("ui.model.fallback")}</span>
              <span className="sub">{t("ui.model.fallbackHelp")}</span>
            </div>
            {models.main && models.fallbacks.length < 3 && (
              <Button onClick={addFallback}>
                <Plus size={15} />
                {t("ui.model.addFallback")}
              </Button>
            )}
          </div>
          {ranked.map(({ f, rank }) => (
            <Fragment key={rank}>
              <div className="backup">
                <i className="n">{rank + 1}</i>
                <ModelPicker
                  label={t("ui.model.fallbackN", { n: rank + 1 })}
                  providers={providers}
                  value={f}
                  compact
                  onPick={(pid, m) => pickFallback(rank, pid, m)}
                  onManual={() => setTyping(rank)}
                />
                <button
                  type="button"
                  className="icon-btn"
                  aria-label={t("ui.model.removeFallbackN", { n: rank + 1 })}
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
        </div>
      )}
      {error && <p className="msg bad">{error}</p>}
    </section>
  );
}
