import { describe, expect, it } from "vitest";
import { agentBrand, providerBrand, serviceBrand } from "./brand";

describe("brand", () => {
  it("maps agent kinds", () => {
    expect(agentBrand("codex")).toBe("codex");
    expect(agentBrand("grok")).toBe("grok");
    expect(agentBrand("mystery")).toBe("terminal");
    expect(agentBrand(null)).toBe("terminal");
  });
  it("maps service addresses", () => {
    expect(serviceBrand("https://api.openai.com/v1")).toBe("openai");
    expect(serviceBrand("https://api.anthropic.com")).toBe("claude");
    expect(serviceBrand("https://api.x.ai/v1")).toBe("xai");
    expect(serviceBrand("https://openrouter.ai/api/v1")).toBe("openrouter");
    expect(
      serviceBrand("https://generativelanguage.googleapis.com/v1beta/openai"),
    ).toBe("gemini");
    expect(serviceBrand("http://10.0.0.5:11434/v1", "lan")).toBe("ollama");
  });
  it("falls back to cpu for local and cloud for the rest", () => {
    expect(serviceBrand("http://127.0.0.1:8080/v1", "local")).toBe("cpu");
    expect(serviceBrand("https://example.com/v1", "cloud")).toBe("cloud");
  });
  it("chooses by mode", () => {
    const base = { base_url: "", locality: "cloud" as const };
    expect(
      providerBrand({ ...base, mode: "agent", agent_kind: "cursor" }),
    ).toBe("cursor");
  });
});
