import type { Locality, Provider } from "./api";

export const LOCALITY: Record<Locality, string> = {
  local: "本機",
  lan: "區網",
  cloud: "雲端",
};

function host(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

/** The one sentence that says where a service sends the conversation. */
export function sendsTo(p: Provider): string {
  if (p.mode === "agent") return `對話會送到 ${p.name} 的雲端服務`;
  return `對話會送到 ${host(p.base_url)}（${LOCALITY[p.locality]}）`;
}
