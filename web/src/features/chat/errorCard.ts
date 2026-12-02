import { t } from "../../i18n";
import type { PlanRow, Provider } from "../../lib/api";
import { codedText } from "../../lib/codedText";
import { resetClock } from "../../lib/planReset";

/** The buttons a failed answer can offer. */
export type CardAction =
  | "fallback"
  | "retry"
  | "later"
  | "usage"
  | "models"
  | "bot";

export type ErrorCardInfo = {
  title: string;
  /** When it recovers, or what to do; null when there is nothing to add. */
  detail: string | null;
  actions: CardAction[];
};

export type ErrorCtx = {
  provider: Provider | undefined;
  /** Name of the Bot's fallback model, when it has one. */
  fallback: string | null;
  now?: Date;
};

/** The row the allowance ran out on (or the one that resets), with its reset. */
export function planRecovery(
  p: Provider | undefined,
  now: Date = new Date(),
): { row: PlanRow | null; resetAt: string | null } {
  const rows = p?.plan?.rows ?? [];
  const row =
    rows.find((r) => r.severity === "critical") ??
    rows.find((r) => r.resets_at_ms !== null) ??
    null;
  if (!row) return { row: null, resetAt: null };
  if (row.resets_at_ms !== null && row.resets_at_ms > now.getTime())
    return { row, resetAt: resetClock(row.resets_at_ms, now) };
  return { row, resetAt: null };
}

const join = (parts: (string | null)[]) => {
  const text = parts.filter(Boolean).join(t("chat.err.join"));
  return text ? `${text}${t("chat.err.end")}` : null;
};

/** What a failed answer says in plain words, and which buttons it offers. */
export function describeError(
  error: { kind: string | null; message: string },
  ctx: ErrorCtx,
): ErrorCardInfo {
  const said = codedText(error.message);
  const p = ctx.provider;
  const name = p?.name ?? t("chat.err.service");
  const agent = p?.mode === "agent";
  const via = ctx.fallback ? t("chat.err.viaFallback") : null;
  const fb: CardAction[] = ctx.fallback ? ["fallback"] : [];
  const { row, resetAt } = planRecovery(p, ctx.now);
  switch (error.kind) {
    case "quota_exceeded":
      return {
        title: row
          ? t("chat.err.quotaRow", { name, row: codedText(row.label) })
          : t("chat.err.quota", { name }),
        detail: join([
          resetAt ? t("chat.err.resets", { at: resetAt }) : null,
          via,
        ]),
        actions: [...fb, "later", ...(p?.plan ? (["usage"] as const) : [])],
      };
    case "temporary":
      return {
        title: t("chat.err.busy", { name }),
        detail: join([
          resetAt ? t("chat.err.resets", { at: resetAt }) : t("chat.err.soon"),
          via,
        ]),
        actions: [...fb, "later", ...(p?.plan ? (["usage"] as const) : [])],
      };
    case "auth_invalid":
      return agent
        ? {
            title: t("chat.err.reauth", { name }),
            detail: p?.login
              ? t("chat.err.reauthCmd", { cmd: p.login })
              : t("chat.err.reauthPlain"),
            actions: [...fb, "retry"],
          }
        : {
            title: t("chat.err.badKey", { name }),
            detail: join([t("chat.err.badKeyHint")]),
            actions: [...fb, "retry", "models"],
          };
    case "unreachable":
      return {
        title: t("chat.err.unreachable", { name }),
        detail: join([t("chat.err.unreachableHint"), via]),
        actions: [...fb, "later"],
      };
    case "context_too_long":
      return {
        title: t("chat.err.tooLong"),
        detail: join([t("chat.err.tooLongHint")]),
        actions: [...fb],
      };
    case "unsupported":
      return {
        title: t("chat.err.unsupported", { name }),
        detail: join([said || null, via]),
        actions: [...fb, "models"],
      };
    case "interrupted":
      return {
        title: t("chat.err.interrupted"),
        detail: null,
        actions: ["retry"],
      };
    case "no_model":
      return {
        title: t("chat.err.noModel"),
        detail: t("chat.err.noModelHint"),
        actions: ["bot"],
      };
    default:
      return {
        title: said || t("chat.err.other"),
        detail: via ? `${via}${t("chat.err.end")}` : null,
        actions: [...fb, "retry"],
      };
  }
}

/** The label of each button. */
export function actionLabel(a: CardAction): string {
  return t(`chat.err.${a}`);
}
