/** The ways to connect a model, one row each on the second step. */
export type Way = "ollama" | "cloud" | "agent";

export type ModelStep = {
  /** A service is already saved (the user came back with "上一步"). */
  existing: boolean;
  /** The row that is open. */
  way: Way | null;
  /** Which rows have passed their test. */
  passed: Partial<Record<Way, boolean>>;
};

/** "下一步" works only when a service exists or the open row passed its test. */
export function canNext(s: ModelStep): boolean {
  if (s.existing) return true;
  return s.way !== null && s.passed[s.way] === true;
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

export const STEP_TEXT = {
  1: { title: "設定密碼", sub: "之後打開這個網頁，都要用它登入" },
  2: { title: "接一個模型", sub: "Bot 要靠它思考" },
  3: { title: "選一個範本", sub: "之後隨時可以改" },
} as const;
