import { type Key, t } from "../i18n";
import type { NeedState, NeedsReport } from "./api/system";

/** The name of one thing AnyBot needs. */
export function needName(id: string): string {
  return t(`system.needs.name.${id}` as Key);
}

/** What does not work without it. */
export function needWhy(id: string): string {
  return t(`system.needs.why.${id}` as Key);
}

/** What is missing or too old. */
export function lacking(report: NeedsReport | undefined): NeedState[] {
  return report ? report.items.filter((i) => i.state !== "ok") : [];
}

/** The sentence under a machine that lacks something (the screen driver has its own sentence there). */
export function lacksNote(
  report: NeedsReport | undefined,
  isHost: boolean,
): string | null {
  const names = lacking(report)
    .filter((i) => i.id !== "screen_driver")
    // the external agents run on the host, never on a hand
    .filter((i) => isHost || i.id !== "node")
    .map((i) => needName(i.id));
  if (names.length === 0) return null;
  return t(isHost ? "system.needs.lacksHost" : "system.needs.lacksHand", {
    names: names.join(t("system.needs.sep")),
  });
}
