import type { TestResult } from "../../lib/api";

/** The ways to connect a model, one row each on the second step. */
export type Way = "ollama" | "cloud" | "agent";

/** What an address answered, or that it is being asked right now. */
export type Check = TestResult | "trying";

export type ModelStep = {
  /** A service is already saved (the user came back with "上一步"). */
  existing: boolean;
  /** The row that is chosen. */
  way: Way | null;
  /** Which rows have all they need to be tried. */
  ready: Partial<Record<Way, boolean>>;
};

/** "下一步" works when a service exists or the chosen row can be tried. */
export function canNext(s: ModelStep): boolean {
  if (s.existing) return true;
  return s.way !== null && s.ready[s.way] === true;
}

/** The words after "找到": the host of a service address. */
export function hostOf(url: string): string {
  try {
    return new URL(url).hostname;
  } catch {
    return url;
  }
}

/** How a key of each service starts. A bare `sk-` says nothing: many services hand those out. */
const KEY_STARTS: [string, string][] = [
  ["sk-ant-", "Claude"],
  ["sk-or-", "OpenRouter"],
  ["xai-", "xAI"],
  ["AIza", "Gemini"],
  ["sk-proj-", "OpenAI"],
];

/** Which cloud service a pasted key belongs to; null when it does not say. */
export function serviceOfKey(key: string): string | null {
  const k = key.trim();
  return KEY_STARTS.find(([start]) => k.startsWith(start))?.[1] ?? null;
}

/** The templates offered as cloud APIs, and the page where each hands out its keys. */
export const CLOUD_KEY_PAGES: Record<string, string> = {
  OpenAI: "https://platform.openai.com/api-keys",
  Claude: "https://platform.claude.com/settings/keys",
  xAI: "https://console.x.ai/",
  Gemini: "https://aistudio.google.com/apikey",
  OpenRouter: "https://openrouter.ai/keys",
};
