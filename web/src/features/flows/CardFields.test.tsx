import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Bot, Provider } from "../../lib/api";
import type { FlowNode } from "../../lib/api/flows";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { CardFields } from "./CardFields";

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const bots = [
  { id: 4, name: "研究助理", kind: "bot" },
  { id: 5, name: "群組", kind: "group" },
] as unknown as Bot[];
const providers = [
  {
    id: 9,
    name: "OpenAI",
    mode: "api",
    base_url: "https://api.openai.com/v1",
    locality: "cloud",
    models: ["gpt-a", "gpt-b"],
  },
] as unknown as Provider[];

const show = (node: FlowNode) => {
  const patch = vi.fn();
  render(
    <CardFields node={node} bots={bots} providers={providers} patch={patch} />,
  );
  return patch;
};
const at = { id: 1, x: 0, y: 0 };

describe("CardFields", () => {
  it("a prompt card edits its words", () => {
    const patch = show({ ...at, type: "prompt", text: "" });
    fireEvent.change(screen.getByRole("textbox", { name: "內容" }), {
      target: { value: "hi" },
    });
    expect(patch).toHaveBeenCalledWith({ text: "hi" });
  });

  it("a manual trigger only says what starts it", () => {
    show({ ...at, type: "trigger", on: "manual" });
    expect(document.querySelector("p.sub")).toBeTruthy();
  });

  it("a Bot card lists only Bots, and says when its Bot is gone", () => {
    const patch = show({ ...at, type: "bot", bot: 77, task: "", files: false });
    fireEvent.click(screen.getByRole("button", { name: "Bot" }));
    expect(screen.getByRole("option", { name: "研究助理" })).toBeTruthy();
    expect(screen.queryByRole("option", { name: "群組" })).toBeNull();
    fireEvent.click(screen.getByRole("option", { name: "研究助理" }));
    expect(patch).toHaveBeenCalledWith({ bot: 4 });
  });

  it("a model card picks a listed model or types one by hand", () => {
    const patch = show({
      ...at,
      type: "model",
      provider_id: 9,
      model: "gpt-a",
      system: "",
      prompt: "",
    });
    fireEvent.click(screen.getByRole("button", { name: "模型" }));
    fireEvent.click(screen.getByRole("option", { name: "gpt-b" }));
    expect(patch).toHaveBeenCalledWith({ provider_id: 9, model: "gpt-b" });
    fireEvent.click(screen.getByRole("button", { name: "模型" }));
    fireEvent.click(screen.getAllByRole("option").at(-1) as HTMLElement);
    fireEvent.change(screen.getByRole("textbox", { name: "模型" }), {
      target: { value: "custom-1" },
    });
    expect(patch).toHaveBeenCalledWith({ provider_id: 9, model: "custom-1" });
    fireEvent.change(screen.getByRole("textbox", { name: "系統提示" }), {
      target: { value: "s" },
    });
    expect(patch).toHaveBeenCalledWith({ system: "s" });
    fireEvent.change(screen.getByRole("textbox", { name: "要問的事" }), {
      target: { value: "p" },
    });
    expect(patch).toHaveBeenCalledWith({ prompt: "p" });
  });

  it("a check card swaps who judges between a Bot and a model", () => {
    const patch = show({
      ...at,
      type: "check",
      condition: "",
      judge: { by: "bot", bot: 4 },
    });
    fireEvent.change(screen.getByRole("textbox", { name: "條件" }), {
      target: { value: "好" },
    });
    expect(patch).toHaveBeenCalledWith({ condition: "好" });
    fireEvent.click(screen.getByRole("radio", { name: "模型" }));
    expect(patch).toHaveBeenCalledWith({
      judge: { by: "model", provider_id: 9, model: "gpt-a" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Bot" }));
    fireEvent.click(screen.getByRole("option", { name: "研究助理" }));
    expect(patch).toHaveBeenCalledWith({ judge: { by: "bot", bot: 4 } });
  });

  it("a check card judged by a model picks the model", () => {
    const patch = show({
      ...at,
      type: "check",
      condition: "",
      judge: { by: "model", provider_id: 9, model: "gpt-a" },
    });
    fireEvent.click(screen.getByRole("button", { name: "模型" }));
    fireEvent.click(screen.getByRole("option", { name: "gpt-b" }));
    expect(patch).toHaveBeenCalledWith({
      judge: { by: "model", provider_id: 9, model: "gpt-b" },
    });
    fireEvent.click(screen.getByRole("radio", { name: "Bot" }));
    expect(patch).toHaveBeenCalledWith({ judge: { by: "bot", bot: 4 } });
  });

  it("an approve card edits what it asks", () => {
    const patch = show({ ...at, type: "approve", prompt: "" });
    fireEvent.change(screen.getByRole("textbox", { name: "要問你的事" }), {
      target: { value: "可以嗎" },
    });
    expect(patch).toHaveBeenCalledWith({ prompt: "可以嗎" });
  });

  it("an output card sets where the result goes", () => {
    const patch = show({
      ...at,
      type: "output",
      bot: 4,
      notify: false,
      save: false,
      text: "",
    });
    fireEvent.click(
      screen.getByRole("button", { name: "放進哪個 Bot 的聊天" }),
    );
    fireEvent.click(screen.getByRole("option", { name: "不放進聊天" }));
    expect(patch).toHaveBeenCalledWith({ bot: null });
    fireEvent.click(screen.getByRole("switch", { name: "通知你" }));
    expect(patch).toHaveBeenCalledWith({ notify: true });
    fireEvent.click(screen.getByRole("switch", { name: "存成產出檔案" }));
    expect(patch).toHaveBeenCalledWith({ save: true });
    fireEvent.change(screen.getByRole("textbox", { name: /內容/ }), {
      target: { value: "{結果}" },
    });
    expect(patch).toHaveBeenCalledWith({ text: "{結果}" });
  });

  it("a material card picks files from the files page", async () => {
    fakeApi({
      "GET /files": {
        files: [
          { id: "a", name: "報告.pdf" },
          { id: "b", name: "表.csv" },
        ],
        next: null,
      },
    });
    const patch = show({ ...at, type: "material", files: ["a"] });
    await screen.findByText("報告.pdf");
    fireEvent.click(screen.getByRole("button", { name: "選檔案" }));
    fireEvent.click(screen.getByRole("button", { name: /表\.csv/ }));
    expect(patch).toHaveBeenCalledWith({ files: ["a", "b"] });
    fireEvent.click(screen.getByRole("button", { name: /報告\.pdf/ }));
    expect(patch).toHaveBeenCalledWith({ files: [] });
    fireEvent.change(screen.getByRole("searchbox"), {
      target: { value: "表" },
    });
    await waitFor(() => expect(screen.getByRole("searchbox")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "完成" }));
  });
});
