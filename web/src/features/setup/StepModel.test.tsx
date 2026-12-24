import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { StepModel } from "./StepModel";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const TEMPLATES = {
  templates: [
    {
      name: "OpenAI",
      protocol: "openai",
      base_url: "https://api.openai.com/v1",
    },
    {
      name: "Claude",
      protocol: "anthropic",
      base_url: "https://api.anthropic.com",
    },
    { name: "Other", protocol: "openai", base_url: "http://x" },
  ],
  agents: [
    {
      kind: "claude",
      name: "Claude Code",
      command: "claude",
      program: "claude",
      login: "claude login",
      downloads: false,
      installed: true,
    },
  ],
};

function setup(routes: Record<string, unknown> = {}) {
  const api = fakeApi({
    "GET /providers": { providers: [] },
    "GET /providers/templates": TEMPLATES,
    "POST /setup/ollama-scan": { urls: [] },
    ...routes,
  });
  const next = vi.fn();
  render(<StepModel next={next} />);
  return { api, next };
}

const nextBtn = () =>
  screen.getByRole("button", { name: t("setup.next") }) as HTMLButtonElement;
const openRow = (title: string) =>
  fireEvent.click(screen.getByRole("button", { name: new RegExp(title) }));

describe("StepModel", () => {
  it("shows not-found when the scan finds nothing and keeps next disabled", async () => {
    setup();
    await screen.findByText(t("setup.notFound"));
    expect(nextBtn().disabled).toBe(true);
  });

  // FR-set-29
  it("a found Ollama that tests ok is selected and saved on next", async () => {
    const { api, next } = setup({
      "POST /setup/ollama-scan": { urls: ["http://192.168.1.5:11434/v1"] },
      "POST /providers/test": { ok: true, models: ["a", "b"] },
      "POST /providers": { id: 7 },
      "POST /providers/:id/test": { ok: true, models: ["a"] },
    });
    await screen.findByText(t("setup.foundHost", { host: "192.168.1.5" }));
    await waitFor(() => expect(nextBtn().disabled).toBe(false));
    openRow(t("setup.ollamaTitle"));
    await screen.findByText(t("setup.connected", { n: 2 }));
    fireEvent.click(nextBtn());
    await waitFor(() => expect(next).toHaveBeenCalled());
    expect(api.called("POST /providers/test")[0].body).toEqual({
      base_url: "http://192.168.1.5:11434/v1",
      protocol: "openai",
    });
    expect(api.called("POST /providers")[0].body).toEqual({
      name: "Ollama",
      protocol: "openai",
      base_url: "http://192.168.1.5:11434/v1",
    });
    expect(api.called("POST /providers/:id/test")).toHaveLength(1);
  });

  it("an existing service lets you go next without testing", async () => {
    const { next, api } = setup({
      "GET /providers": {
        providers: [{ id: 1, name: "Mine", models: [] }],
      },
    });
    await screen.findByText(t("setup.haveService", { name: "Mine" }));
    fireEvent.click(nextBtn());
    await waitFor(() => expect(next).toHaveBeenCalled());
    expect(api.called("POST /providers")).toHaveLength(0);
  });

  it("cloud: only the known templates are offered, a failed try shows its message and saves nothing", async () => {
    const { api, next } = setup({
      "POST /providers/test": {
        ok: false,
        error: { kind: "auth", message: "bad key" },
      },
    });
    await screen.findByText(t("setup.notFound"));
    openRow(t("setup.cloudTitle"));
    expect(screen.queryByRole("button", { name: "Other" })).toBeNull();
    fireEvent.click(await screen.findByText("Claude"));
    // someone without a key yet gets to the page of the service that is chosen
    const link = screen.getByRole("link", {
      name: t("setup.getKey", { name: "Claude" }),
    });
    expect(link.getAttribute("href")).toBe(
      "https://platform.claude.com/settings/keys",
    );
    const [key] = document.querySelectorAll('input[type="password"]');
    fireEvent.change(key, { target: { value: "sk-1" } });
    fireEvent.click(nextBtn());
    await screen.findByText("bad key");
    expect(api.called("POST /providers/test")[0].body).toEqual({
      base_url: "https://api.anthropic.com",
      protocol: "anthropic",
      key: "sk-1",
    });
    expect(next).not.toHaveBeenCalled();
    expect(api.called("POST /providers")).toHaveLength(0);
    // a new key clears the answer and can be tried again
    fireEvent.change(key, { target: { value: "sk-2" } });
    expect(screen.queryByText("bad key")).toBeNull();
    expect(nextBtn().disabled).toBe(false);
  });

  it("a server's coded reason is said in words", async () => {
    setup({
      "POST /providers/test": {
        ok: false,
        error: {
          kind: "unreachable",
          message: '@i18n:{"code":"kind_unreachable","params":{}}',
        },
      },
    });
    await screen.findByText(t("setup.notFound"));
    openRow(t("setup.ollamaTitle"));
    fireEvent.change(screen.getByLabelText(t("setup.address")), {
      target: { value: "http://x/v1" },
    });
    fireEvent.click(nextBtn());
    expect(await screen.findByText(t("err.kind_unreachable"))).toBeTruthy();
  });

  it("cloud: next tries it, then saves it with the key and an edited address", async () => {
    const { api, next } = setup({
      "POST /providers/test": { ok: true, models: ["m"] },
      "POST /providers": { id: 3 },
      "POST /providers/:id/test": { ok: true, models: [] },
    });
    await screen.findByText(t("setup.notFound"));
    openRow(t("setup.cloudTitle"));
    expect(nextBtn().disabled).toBe(true);
    const [key] = document.querySelectorAll('input[type="password"]');
    fireEvent.change(key, { target: { value: "k" } });
    fireEvent.click(
      screen.getByRole("button", { name: t("setup.otherAddress") }),
    );
    const url = screen.getByLabelText(t("setup.address")) as HTMLInputElement;
    expect(url.value).toBe("https://api.openai.com/v1");
    fireEvent.change(url, { target: { value: "http://proxy/v1" } });
    fireEvent.click(nextBtn());
    await waitFor(() => expect(next).toHaveBeenCalled());
    expect(api.called("POST /providers")[0].body).toEqual({
      name: "OpenAI",
      protocol: "openai",
      base_url: "http://proxy/v1",
      key: "k",
    });
  });

  it("a failed save shows the server's message and stays on the step", async () => {
    const { next } = setup({
      "POST /providers/test": { ok: true, models: [] },
      "POST /providers": () => reply(400, { error: "name taken" }),
    });
    await screen.findByText(t("setup.notFound"));
    openRow(t("setup.cloudTitle"));
    const [key] = document.querySelectorAll('input[type="password"]');
    fireEvent.change(key, { target: { value: "k" } });
    fireEvent.click(nextBtn());
    await screen.findByText(/name taken/);
    expect(next).not.toHaveBeenCalled();
  });

  it("a try that cannot reach the host says so and can be repeated", async () => {
    const { next } = setup({ "POST /providers/test": () => reply(500, {}) });
    await screen.findByText(t("setup.notFound"));
    openRow(t("setup.ollamaTitle"));
    fireEvent.change(screen.getByLabelText(t("setup.address")), {
      target: { value: "http://x/v1" },
    });
    fireEvent.click(nextBtn());
    await waitFor(() =>
      expect(document.querySelector(".msg.bad")).toBeTruthy(),
    );
    expect(next).not.toHaveBeenCalled();
    expect(nextBtn().disabled).toBe(false);
  });

  it("with a service already there, closing a row that failed gives up on it", async () => {
    const { next } = setup({
      "GET /providers": {
        providers: [{ id: 1, name: "Mine", models: [] }],
      },
      "POST /providers/test": {
        ok: false,
        error: { kind: "auth", message: "bad key" },
      },
    });
    await screen.findByText(t("setup.haveService", { name: "Mine" }));
    openRow(t("setup.cloudTitle"));
    const [key] = document.querySelectorAll('input[type="password"]');
    fireEvent.change(key, { target: { value: "k" } });
    await waitFor(() => expect(nextBtn().disabled).toBe(false));
    fireEvent.click(nextBtn());
    await screen.findByText("bad key");
    openRow(t("setup.cloudTitle"));
    fireEvent.click(nextBtn());
    await waitFor(() => expect(next).toHaveBeenCalled());
  });

  it("agent: a passing agent is added, tested and marked passed", async () => {
    const { api } = setup({
      "POST /providers": { id: 9 },
      "POST /providers/:id/test": {
        state: "ok",
        level: "A",
        agent: "claude",
        message: "",
      },
    });
    await screen.findByText(t("setup.notFound"));
    openRow(t("setup.agentTitle"));
    fireEvent.click(await screen.findByText("Claude Code"));
    await screen.findByLabelText(t("setup.testPassed"));
    expect(api.called("POST /providers")[0].body).toEqual({
      mode: "agent",
      agent_kind: "claude",
    });
    expect(api.called("DELETE /providers/:id")).toHaveLength(0);
    expect(nextBtn().disabled).toBe(false);
  });

  it("agent: a failing agent is removed again and next stays disabled", async () => {
    const { api } = setup({
      "POST /providers": { id: 9 },
      "POST /providers/:id/test": {
        state: "login",
        level: "A",
        agent: null,
        message: "",
      },
      "DELETE /providers/:id": { ok: true },
    });
    await screen.findByText(t("setup.notFound"));
    openRow(t("setup.agentTitle"));
    fireEvent.click(await screen.findByText("Claude Code"));
    await waitFor(() =>
      expect(api.called("DELETE /providers/:id")).toHaveLength(1),
    );
    expect(api.called("DELETE /providers/:id")[0].path).toBe("/providers/9");
    expect(nextBtn().disabled).toBe(true);
  });

  it("agent: an API error while adding is shown", async () => {
    setup({ "POST /providers": () => reply(500, { error: "boom" }) });
    await screen.findByText(t("setup.notFound"));
    openRow(t("setup.agentTitle"));
    fireEvent.click(await screen.findByText("Claude Code"));
    await waitFor(() =>
      expect(document.querySelector(".msg.bad")).toBeTruthy(),
    );
  });

  it("a pasted key picks the service it belongs to", async () => {
    const { api } = setup({
      "POST /providers/test": {
        ok: false,
        error: { kind: "x", message: "no" },
      },
    });
    await screen.findByText(t("setup.notFound"));
    openRow(t("setup.cloudTitle"));
    await screen.findByText("Claude");
    const [key] = document.querySelectorAll('input[type="password"]');
    fireEvent.change(key, { target: { value: "sk-ant-abc" } });
    fireEvent.click(nextBtn());
    await screen.findByText("no");
    expect(api.called("POST /providers/test")[0].body).toMatchObject({
      base_url: "https://api.anthropic.com",
      protocol: "anthropic",
    });
  });

  it("a key goes to the address typed by hand, whoever's it looks like", async () => {
    const { api } = setup({
      "POST /providers/test": {
        ok: false,
        error: { kind: "x", message: "no" },
      },
    });
    await screen.findByText(t("setup.notFound"));
    openRow(t("setup.cloudTitle"));
    fireEvent.click(
      screen.getByRole("button", { name: t("setup.otherAddress") }),
    );
    fireEvent.change(screen.getByLabelText(t("setup.address")), {
      target: { value: "http://proxy/v1" },
    });
    const [key] = document.querySelectorAll('input[type="password"]');
    fireEvent.change(key, { target: { value: "sk-ant-abc" } });
    fireEvent.click(nextBtn());
    await screen.findByText("no");
    expect(api.called("POST /providers/test")[0].body).toMatchObject({
      base_url: "http://proxy/v1",
    });
  });
});
