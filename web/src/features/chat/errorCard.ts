import type { PlanRow, Provider } from "../../lib/api";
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
  const text = parts.filter(Boolean).join("。");
  return text ? `${text}。` : null;
};

/** What a failed answer says in plain words, and which buttons it offers. */
export function describeError(
  error: { kind: string | null; message: string },
  ctx: ErrorCtx,
): ErrorCardInfo {
  const p = ctx.provider;
  const name = p?.name ?? "模型服務";
  const agent = p?.mode === "agent";
  const via = ctx.fallback ? "也可以先用備用模型回答這一題" : null;
  const fb: CardAction[] = ctx.fallback ? ["fallback"] : [];
  const { row, resetAt } = planRecovery(p, ctx.now);
  switch (error.kind) {
    case "quota_exceeded":
      return {
        title: row
          ? `${name} 的「${row.label}」額度用完了`
          : `${name} 的額度用完了`,
        detail: join([resetAt ? `${resetAt} 會恢復` : null, via]),
        actions: [...fb, "later", ...(p?.plan ? (["usage"] as const) : [])],
      };
    case "temporary":
      return {
        title: `${name} 暫時沒空`,
        detail: join([resetAt ? `${resetAt} 會恢復` : "通常過一會兒就好", via]),
        actions: [...fb, "later", ...(p?.plan ? (["usage"] as const) : [])],
      };
    case "auth_invalid":
      return agent
        ? {
            title: `${name} 需要重新登入`,
            detail: p?.login
              ? `在主機上執行「${p.login}」登入後，再按重試`
              : "在主機上重新登入後，再按重試",
            actions: [...fb, "retry"],
          }
        : {
            title: `${name} 的金鑰不能用`,
            detail: join(["到 管理 › 模型 換一把金鑰，再按重試"]),
            actions: [...fb, "retry", "models"],
          };
    case "unreachable":
      return {
        title: `連不上 ${name}`,
        detail: join(["確認它在執行、網路是通的", via]),
        actions: [...fb, "later"],
      };
    case "context_too_long":
      return {
        title: "這段對話太長，模型放不下",
        detail: join(["開一個新對話，或換一個容量大的模型"]),
        actions: [...fb],
      };
    case "unsupported":
      return {
        title: `${name} 不支援這個要求`,
        detail: join([error.message || null, via]),
        actions: [...fb, "models"],
      };
    case "interrupted":
      return {
        title: "主機中途重開了，這一題沒答完",
        detail: null,
        actions: ["retry"],
      };
    case "no_model":
      return {
        title: "這個 Bot 還沒有設定模型",
        detail: "到 Bot 的設定選一個模型",
        actions: ["bot"],
      };
    default:
      return {
        title: error.message || "回答時出了點問題",
        detail: via ? `${via}。` : null,
        actions: [...fb, "retry"],
      };
  }
}

/** The label of each button. */
export const ACTION_LABEL: Record<CardAction, string> = {
  fallback: "用備用模型",
  retry: "重試",
  later: "稍後重試",
  usage: "看用量",
  models: "去設定",
  bot: "設定模型",
};
