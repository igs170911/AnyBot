import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type Provider } from "../../lib/api";
import { type EmbedState, memoryApi } from "../../lib/memoryApi";
import { resetToasts } from "../../ui/toastStore";
import { EmbedSection } from "./EmbedSection";

const svc = (over: Partial<Provider>): Provider =>
  ({
    id: 5,
    name: "LAN",
    protocol: "openai",
    mode: "api",
    base_url: "http://10.0.0.9:11434/v1",
    ...over,
  }) as Provider;

const state = (over: Partial<EmbedState> = {}): EmbedState => ({
  source: "builtin",
  provider: 0,
  model: "",
  meaning: { state: "ready", done: 4, total: 4 },
  using: "bge-small-zh-v1.5",
  vectors: [{ model: "bge-small-zh-v1.5", count: 4 }],
  ...over,
});

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
  vi.spyOn(api, "providers").mockResolvedValue([
    svc({}),
    svc({ id: 6, name: "Claude", protocol: "acp", mode: "agent" }),
  ]);
});

afterEach(() => {
  cleanup();
  resetToasts();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

async function open() {
  render(<EmbedSection />);
  fireEvent.click(await screen.findByText("意思搜尋用的模型"));
}

describe("EmbedSection", () => {
  // FR-mem-10
  it("shows_the_model_in_use_and_which_model_made_the_vectors", async () => {
    vi.spyOn(memoryApi, "embedder").mockResolvedValue(state());
    await open();
    expect(screen.getByText(/目前用：bge-small-zh-v1\.5/)).toBeTruthy();
    expect(screen.getByText(/bge-small-zh-v1\.5 \(4\)/)).toBeTruthy();
    // the built-in model has nothing to test
    expect(screen.queryByText("測試")).toBeNull();
  });

  // FR-mem-10
  it("tests_a_remote_model_and_shows_dimension_and_latency", async () => {
    vi.spyOn(memoryApi, "embedder").mockResolvedValue(
      state({ source: "ollama", provider: 5, model: "bge-m3" }),
    );
    const test = vi
      .spyOn(memoryApi, "testEmbedder")
      .mockResolvedValue({ ok: true, dim: 1024, ms: 37 });
    await open();
    fireEvent.click(screen.getByText("測試"));
    expect(
      await screen.findByText(/向量 1024 維，一次約 37 毫秒/),
    ).toBeTruthy();
    expect(test).toHaveBeenCalledWith({
      source: "ollama",
      provider: 5,
      model: "bge-m3",
    });
  });

  it("a_failed_test_says_why_in_words", async () => {
    vi.spyOn(memoryApi, "embedder").mockResolvedValue(
      state({ source: "openai", provider: 5, model: "m" }),
    );
    vi.spyOn(memoryApi, "testEmbedder").mockResolvedValue({
      ok: false,
      kind: "unreachable",
      error: '@i18n:{"code":"kind_unreachable","params":{}}',
    });
    await open();
    fireEvent.click(screen.getByText("測試"));
    expect(await screen.findByText(/不通：連不上這個服務/)).toBeTruthy();
  });

  // FR-mem-10
  it("saving_sends_the_choice_and_a_remote_one_needs_a_service_and_a_name", async () => {
    vi.spyOn(memoryApi, "embedder").mockResolvedValue(state());
    const set = vi
      .spyOn(memoryApi, "setEmbedder")
      .mockResolvedValue(
        state({ source: "ollama", provider: 5, model: "bge-m3" }),
      );
    await open();
    fireEvent.click(screen.getByLabelText("模型來源"));
    fireEvent.click(await screen.findByText("Ollama"));
    const save = screen.getByText("改用這個模型").closest("button");
    expect(save?.disabled).toBe(true);
    fireEvent.click(screen.getByLabelText("模型服務"));
    fireEvent.click(await screen.findByText(/LAN \(http/));
    fireEvent.change(screen.getByLabelText("模型名稱"), {
      target: { value: "bge-m3" },
    });
    expect(save?.disabled).toBe(false);
    fireEvent.click(screen.getByText("改用這個模型"));
    await waitFor(() =>
      expect(set).toHaveBeenCalledWith({
        source: "ollama",
        provider: 5,
        model: "bge-m3",
      }),
    );
    // only services with an address and the OpenAI protocol are offered
    expect(screen.queryByText(/Claude/)).toBeNull();
  });

  it("shows_the_rebuild_progress", async () => {
    vi.spyOn(memoryApi, "embedder").mockResolvedValue(
      state({ meaning: { state: "indexing", done: 3, total: 10 } }),
    );
    await open();
    expect(screen.getByText(/建索引 3／10 段/)).toBeTruthy();
  });
});
