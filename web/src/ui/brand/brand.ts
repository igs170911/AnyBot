//! Which brand a service or agent belongs to.

import type { Locality } from "../../lib/api";

export type Brand =
  | "claude"
  | "codex"
  | "gemini"
  | "cursor"
  | "opencode"
  | "grok"
  | "openai"
  | "xai"
  | "openrouter"
  | "ollama"
  | "terminal"
  | "cpu"
  | "cloud";

const AGENTS: Record<string, Brand> = {
  claude: "claude",
  codex: "codex",
  gemini: "gemini",
  cursor: "cursor",
  opencode: "opencode",
  grok: "grok",
};

const HOSTS: [RegExp, Brand][] = [
  [/openai\.com$/, "openai"],
  [/anthropic\.com$/, "claude"],
  [/x\.ai$/, "xai"],
  [/googleapis\.com$/, "gemini"],
  [/openrouter\.ai$/, "openrouter"],
];

function hostname(url: string): string {
  try {
    return new URL(url).hostname;
  } catch {
    return "";
  }
}

/** The brand of an external agent kind; unknown kinds get the terminal tile. */
export function agentBrand(kind: string | null | undefined): Brand {
  return (kind && AGENTS[kind]) || "terminal";
}

/** The brand of an API service, from its address (and port 11434 for Ollama). */
export function serviceBrand(
  baseUrl: string,
  locality: Locality = "cloud",
): Brand {
  const h = hostname(baseUrl);
  const hit = HOSTS.find(([re]) => re.test(h));
  if (hit) return hit[1];
  if (baseUrl.includes(":11434")) return "ollama";
  return locality === "cloud" ? "cloud" : "cpu";
}

/** The brand of a saved service of either kind. */
export function providerBrand(p: {
  mode: "api" | "agent";
  agent_kind: string | null;
  base_url: string;
  locality: Locality;
}): Brand {
  return p.mode === "agent"
    ? agentBrand(p.agent_kind)
    : serviceBrand(p.base_url, p.locality);
}
