import { useEffect, useState } from "react";
import { api, type Bot, type Provider } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import type { ErrorEnv } from "./ErrorCard";

/** What the error card needs to know: the services (with their allowance) and the Bot's fallback. */
export function useErrorEnv(bot: Bot): ErrorEnv {
  const [providers, setProviders] = useState<Provider[]>([]);
  const [fallback, setFallback] = useState<string | null>(null);
  const [mainId, setMainId] = useState<number | null>(null);

  useEffect(() => {
    let alive = true;
    const load = () =>
      api
        .providers()
        .then((l) => alive && setProviders(l))
        .catch(() => {});
    void load();
    // another device's answer may report a new allowance
    const off = onServerEvent((e) => {
      if (e.kind === "provider.plan") void load();
    });
    return () => {
      alive = false;
      off();
    };
  }, []);

  useEffect(() => {
    if (bot.kind !== "bot") return;
    let alive = true;
    api
      .bot(bot.id)
      .then((b) => {
        if (!alive) return;
        setMainId(b.models.main?.provider_id ?? null);
        const f = b.models.fallbacks[0];
        const same = f?.provider_id === b.models.main?.provider_id;
        const p = providers.find((x) => x.id === f?.provider_id);
        setFallback(f ? (same ? f.model : (p?.name ?? f.model)) : null);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [bot.id, bot.kind, providers]);

  return {
    // a failed answer may not name its service: it was the Bot's main one
    provider: (id) => providers.find((p) => p.id === (id ?? mainId)),
    fallback,
    botId: bot.id,
  };
}
