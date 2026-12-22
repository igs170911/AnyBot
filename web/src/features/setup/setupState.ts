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

/** Only these templates are offered as cloud APIs. */
export const CLOUD_NAMES = ["OpenAI", "Claude", "xAI", "Gemini", "OpenRouter"];
