import { CircleAlert } from "lucide-react";
import { t, useT } from "../../i18n";
import type { BotItem, Provider } from "../../lib/api";
import {
  actionLabel,
  type CardAction,
  describeError,
} from "../../lib/errorPlan";
import { go } from "../../lib/router";
import { Button } from "../../ui/Button";
import "./errorCard.css";

/** What a failed answer's card needs from the chat. */
export type ErrorEnv = {
  provider: (id: number | null) => Provider | undefined;
  fallback: string | null;
  botId: number;
};

/**
 * A failed answer: what happened in plain words, when it recovers, and the
 * buttons that make sense. `again` and `useFallback` are only given for the
 * last answer of an idle chat, so older failures show the words only.
 */
export function ErrorCard(props: {
  item: BotItem;
  /** Absent for a read-only copy (the inherited part of a forked chat): words only. */
  env?: ErrorEnv;
  again?: () => void;
  useFallback?: () => void;
}) {
  useT();
  const { item, env } = props;
  if (!item.error) return null;
  const provider = env?.provider(item.provider_id ?? null);
  const info = describeError(item.error, {
    provider,
    fallback: env?.fallback ?? null,
  });
  const run: Record<CardAction, (() => void) | undefined> = {
    fallback: props.useFallback,
    retry: props.again,
    later: props.again,
    usage: () => go(`#/manage/models/${provider?.id ?? ""}`),
    models: () => go("#/manage/models"),
    bot: () => go(`#/manage/bot/${env?.botId}`),
  };
  const buttons = env ? info.actions.filter((a) => run[a]) : [];
  return (
    <div className="err-card" role="alert">
      <CircleAlert size={18} />
      <div className="err-body">
        <b>{info.title}</b>
        {info.detail ? <p>{info.detail}</p> : null}
        {buttons.length > 0 ? (
          <div className="err-actions">
            {buttons.map((a, i) => (
              <Button
                key={a}
                size="sm"
                variant={i === 0 && a === "fallback" ? "primary" : "secondary"}
                onClick={run[a]}
              >
                {a === "fallback" && env?.fallback
                  ? t("chat.err.withModel", {
                      label: actionLabel(a),
                      model: env.fallback,
                    })
                  : actionLabel(a)}
              </Button>
            ))}
          </div>
        ) : null}
      </div>
    </div>
  );
}
