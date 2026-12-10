import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../i18n";
import { api, type Provider } from "../../lib/api";
import { codedText } from "../../lib/codedText";
import {
  type EmbedChoice,
  type EmbedSource,
  type EmbedState,
  type EmbedTest,
  memoryApi,
} from "../../lib/memoryApi";
import { Button } from "../../ui/Button";
import { Disclosure } from "../../ui/Disclosure";
import { FieldRow } from "../../ui/FieldRow";
import { Select } from "../../ui/Select";
import { StatusPill } from "../../ui/StatusPill";
import { TextField } from "../../ui/TextField";
import { saving } from "../../ui/toastStore";

/** Services that speak the OpenAI protocol over an address: what an embeddings call can go to. */
function apiServices(all: Provider[]): Provider[] {
  return all.filter((p) => p.mode === "api" && p.protocol === "openai");
}

/**
 * 「意思搜尋用的模型」 on the memory page (FR-mem-10): the built-in model, or a
 * model of a saved service over Ollama's or the OpenAI-style embeddings API; a
 * test button shows the vector size and the time of one call.
 */
export function EmbedSection() {
  useT();
  const [state, setState] = useState<EmbedState | null>(null);
  const [services, setServices] = useState<Provider[]>([]);
  const [draft, setDraft] = useState<EmbedChoice | null>(null);
  const [result, setResult] = useState<EmbedTest | null>(null);
  const [busy, setBusy] = useState(false);
  const load = useCallback(() => {
    memoryApi
      .embedder()
      .then((s) => {
        setState(s);
        setDraft(
          (d) =>
            d ?? { source: s.source, provider: s.provider, model: s.model },
        );
      })
      .catch(() => undefined);
  }, []);
  useEffect(() => {
    load();
    api
      .providers()
      .then((all) => setServices(apiServices(all)))
      .catch(() => undefined);
  }, [load]);
  // the vectors are made again in the background: look again until they are
  const going = state?.meaning.state === "indexing";
  useEffect(() => {
    if (!going) return;
    const id = setInterval(load, 3000);
    return () => clearInterval(id);
  }, [going, load]);
  if (!state || !draft) return null;
  const remote = draft.source !== "builtin";
  const set = (patch: Partial<EmbedChoice>) => {
    setDraft({ ...draft, ...patch });
    setResult(null);
  };
  const ready = !remote || (draft.provider > 0 && draft.model.trim() !== "");
  const test = async () => {
    setBusy(true);
    setResult(null);
    try {
      setResult(await memoryApi.testEmbedder(draft));
    } catch (e) {
      setResult({ ok: false, kind: "other", error: (e as Error).message });
    }
    setBusy(false);
  };
  const save = async () => {
    const s = await saving(() => memoryApi.setEmbedder(draft));
    if (s) setState(s);
  };
  const made = state.vectors.map((v) => `${v.model} (${v.count})`).join("、");
  return (
    <Disclosure title={t("memory.embed.title")}>
      <FieldRow label={t("memory.embed.source")}>
        <Select<EmbedSource>
          label={t("memory.embed.source")}
          value={draft.source}
          onChange={(source) => set({ source })}
          options={[
            { value: "builtin", label: t("memory.embed.builtin") },
            { value: "ollama", label: t("memory.embed.ollama") },
            { value: "openai", label: t("memory.embed.openai") },
          ]}
        />
      </FieldRow>
      {remote ? (
        <>
          <FieldRow label={t("memory.embed.provider")}>
            <Select<string>
              label={t("memory.embed.provider")}
              value={draft.provider > 0 ? String(draft.provider) : ""}
              placeholder={
                services.length === 0 ? t("memory.embed.noProvider") : undefined
              }
              onChange={(v) => set({ provider: Number(v) })}
              options={services.map((p) => ({
                value: String(p.id),
                label: `${p.name} (${p.base_url})`,
              }))}
            />
          </FieldRow>
          <FieldRow label={t("memory.embed.model")}>
            <TextField
              aria-label={t("memory.embed.model")}
              placeholder={t("memory.embed.modelPlaceholder")}
              value={draft.model}
              onChange={(e) => set({ model: e.target.value })}
            />
          </FieldRow>
          <p className="sub">{t("memory.embed.providerHint")}</p>
        </>
      ) : null}
      <div className="mem-add">
        {remote ? (
          <Button disabled={!ready || busy} onClick={() => void test()}>
            {busy ? t("memory.embed.testing") : t("memory.embed.test")}
          </Button>
        ) : null}
        <Button
          variant="primary"
          disabled={!ready || busy}
          onClick={() => void save()}
        >
          {t("memory.embed.save")}
        </Button>
        {result ? (
          <StatusPill status={result.ok ? "ok" : "error"}>
            {result.ok
              ? t("memory.embed.testOk", { dim: result.dim, ms: result.ms })
              : t("memory.embed.testFailed", { why: codedText(result.error) })}
          </StatusPill>
        ) : null}
      </div>
      <p className="sub">{t("memory.embed.rebuild")}</p>
      <p className="sub">
        {t("memory.embed.using", { name: state.using || "—" })}
        {made ? `・${t("memory.embed.made", { list: made })}` : ""}
        {`・${t(`memory.meaning.${state.meaning.state}`, {
          done: state.meaning.done ?? 0,
          total: state.meaning.total ?? 0,
        })}`}
      </p>
    </Disclosure>
  );
}
