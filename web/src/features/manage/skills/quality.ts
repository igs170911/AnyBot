import { t } from "../../../i18n";
import type { SkillStats } from "../../../lib/api";
import type { Status } from "../../../ui/StatusPill";

/** Formatted overall success rate when at least one non-stopped run settled. */
export function rateText(stats?: SkillStats): string | false {
  if (!stats) return false;
  const total = stats.ok + stats.failed;
  if (total <= 0) return false;
  const pct = Math.round((stats.ok * 100) / total);
  return t("skills.quality.rate", { pct, ok: stats.ok, total });
}

/** Pill status and localised label for one settled (or still pending) skill use. */
export function outcomeBadge(outcome?: string | null): {
  status: Status;
  label: string;
} {
  if (!outcome) {
    return { status: "running", label: t("skills.outcome.pending") };
  }
  if (outcome === "verified" || outcome === "done") {
    return { status: "ok", label: t("skills.outcome.ok") };
  }
  if (outcome === "stopped" || outcome === "interrupted") {
    return { status: "untested", label: t("skills.outcome.stopped") };
  }
  return { status: "error", label: t("skills.outcome.failed") };
}
