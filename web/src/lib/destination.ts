import { t } from "../i18n";
import type { Locality, Provider } from "./api";

export const localityLabel = (l: Locality): string => t(`lib.locality.${l}`);

function host(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

/** The one sentence that says where a service sends the conversation. */
export function sendsTo(p: Provider): string {
  if (p.mode === "agent") return t("lib.sendsToAgent", { name: p.name });
  return t("lib.sendsTo", {
    host: host(p.base_url),
    where: localityLabel(p.locality),
  });
}
