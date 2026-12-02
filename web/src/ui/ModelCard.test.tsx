import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import type { BotModels } from "../lib/api";
import { fakeApi, reply } from "../lib/fakeApi.testutil";
import { ModelCard } from "./ModelCard";
import { provider } from "./provider.testutil";
import { currentToasts, resetToasts } from "./toastStore";

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const ref = (provider_id: number, model: string, thinking = "auto") => ({
  provider_id,
  model,
  thinking,
});
const providers = [
  provider(),
  provider({ id: 2, name: "Local", locality: "local", models: ["llama"] }),
];

function setup(
  initial: BotModels,
  drawer = false,
  extra: Record<string, unknown> = {},
) {
  const api = fakeApi({
    "GET /providers": { providers },
    "PUT /bots/:id/models": (b: unknown) => b,
    ...extra,
  });
  render(<ModelCard id={5} initial={initial} drawer={drawer} />);
  return api;
}
const saved = (api: ReturnType<typeof fakeApi>) =>
  api.called("PUT /bots/:id/models").map((c) => c.body);
async function pick(label: string, model: string) {
  fireEvent.click(screen.getByRole("button", { name: label }));
  fireEvent.click(await screen.findByRole("option", { name: model }));
}

describe("ModelCard", () => {
  it("shows_where_the_main_model_sends_the_conversation", async () => {
    setup({ main: ref(1, "gpt-a"), fallbacks: [] });
    expect(await screen.findByText(/api\.openai\.com/)).toBeTruthy();
  });

  it("picking_a_main_model_saves_models_keeping_thinking_and_toasts_the_change", async () => {
    const api = setup({ main: ref(1, "gpt-a", "deep"), fallbacks: [] });
    await screen.findByText(/api\.openai\.com/);
    await pick(t("ui.model.main"), "llama");
    await waitFor(() => expect(saved(api)).toHaveLength(1));
    expect(saved(api)[0]).toEqual({
      main: ref(2, "llama", "deep"),
      fallbacks: [],
    });
    await waitFor(() => expect(currentToasts()[0]?.kind).toBe("saved"));
    expect(currentToasts()[0].text).toContain("Local");
  });

  it("a_rejected_save_restores_the_old_model_and_toasts_the_reason", async () => {
    setup({ main: ref(1, "gpt-a"), fallbacks: [] }, false, {
      "PUT /bots/:id/models": () => reply(400, { error: "不行" }),
    });
    await screen.findByText(/api\.openai\.com/);
    await pick(t("ui.model.main"), "llama");
    await waitFor(() => expect(currentToasts()[0]?.kind).toBe("error"));
    expect(currentToasts()[0].text).toContain("不行");
    expect(
      screen.getByRole("button", { name: t("ui.model.main") }).textContent,
    ).toContain("gpt-a");
  });

  it("changing_thinking_applies_to_main_and_every_fallback", async () => {
    const api = setup({ main: ref(1, "gpt-a"), fallbacks: [ref(2, "llama")] });
    await screen.findByText(/api\.openai\.com/);
    fireEvent.click(
      screen.getByRole("radio", { name: t("ui.model.thinkDeep") }),
    );
    await waitFor(() => expect(saved(api)).toHaveLength(1));
    expect(saved(api)[0]).toEqual({
      main: ref(1, "gpt-a", "deep"),
      fallbacks: [ref(2, "llama", "deep")],
    });
  });

  it("adds_a_fallback_from_the_first_service_with_models_up_to_three", async () => {
    const api = setup({ main: ref(1, "gpt-a"), fallbacks: [] });
    await screen.findByText(/api\.openai\.com/);
    const add = () =>
      screen.getByRole("button", { name: t("ui.model.addFallback") });
    fireEvent.click(add());
    await waitFor(() => expect(saved(api)).toHaveLength(1));
    expect(saved(api)[0]).toEqual({
      main: ref(1, "gpt-a"),
      fallbacks: [ref(1, "gpt-a")],
    });
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: t("ui.model.fallbackN", { n: 1 }) }),
      ).toBeTruthy(),
    );
  });

  it("no_add_button_at_three_fallbacks_and_removing_one_saves_the_rest", async () => {
    const f = [ref(1, "gpt-a"), ref(1, "gpt-b"), ref(2, "llama")];
    const api = setup({ main: ref(1, "gpt-a"), fallbacks: f });
    await screen.findByText(/api\.openai\.com/);
    expect(
      screen.queryByRole("button", { name: t("ui.model.addFallback") }),
    ).toBeNull();
    fireEvent.click(
      screen.getByRole("button", {
        name: t("ui.model.removeFallbackN", { n: 2 }),
      }),
    );
    await waitFor(() => expect(saved(api)).toHaveLength(1));
    expect((saved(api)[0] as BotModels).fallbacks).toEqual([f[0], f[2]]);
  });

  it("picking_for_a_fallback_replaces_only_that_rank", async () => {
    const api = setup({ main: ref(1, "gpt-a"), fallbacks: [ref(1, "gpt-b")] });
    await screen.findByText(/api\.openai\.com/);
    await pick(t("ui.model.fallbackN", { n: 1 }), "llama");
    await waitFor(() => expect(saved(api)).toHaveLength(1));
    expect((saved(api)[0] as BotModels).fallbacks).toEqual([ref(2, "llama")]);
  });

  it("a_typed_model_name_is_used_for_main", async () => {
    const api = setup({ main: ref(1, "gpt-a"), fallbacks: [] });
    await screen.findByText(/api\.openai\.com/);
    fireEvent.click(screen.getByRole("button", { name: t("ui.model.main") }));
    fireEvent.click(await screen.findByText(t("ui.picker.manual")));
    const use = screen.getByRole("button", { name: t("ui.model.useThis") });
    expect((use as HTMLButtonElement).disabled).toBe(true);
    fireEvent.change(screen.getByLabelText(t("ui.model.service")), {
      target: { value: "2" },
    });
    fireEvent.change(screen.getByLabelText(t("ui.model.name")), {
      target: { value: " my-model " },
    });
    fireEvent.click(use);
    await waitFor(() => expect(saved(api)).toHaveLength(1));
    expect((saved(api)[0] as BotModels).main).toEqual(ref(2, "my-model"));
    expect(screen.queryByLabelText(t("ui.model.name"))).toBeNull();
  });

  it("typing_for_a_fallback_and_cancelling_closes_the_row_without_saving", async () => {
    const api = setup({ main: ref(1, "gpt-a"), fallbacks: [ref(1, "gpt-b")] });
    await screen.findByText(/api\.openai\.com/);
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.model.fallbackN", { n: 1 }) }),
    );
    fireEvent.click(await screen.findByText(t("ui.picker.manual")));
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.model.cancelManual") }),
    );
    expect(screen.queryByLabelText(t("ui.model.name"))).toBeNull();
    expect(saved(api)).toHaveLength(0);
  });

  it("a_failed_service_list_shows_the_load_error", async () => {
    setup({ main: null, fallbacks: [] }, false, {
      "GET /providers": () => reply(500, {}),
    });
    expect(await screen.findByText(t("ui.model.loadFailed"))).toBeTruthy();
    expect(screen.getByText(t("ui.model.addFirst"))).toBeTruthy();
  });

  it("the_drawer_form_has_main_and_thinking_but_no_fallbacks", async () => {
    const api = setup(
      { main: ref(1, "gpt-a"), fallbacks: [ref(2, "llama")] },
      true,
    );
    await screen.findByRole("button", { name: t("ui.model.main") });
    expect(screen.queryByText(t("ui.model.fallback"))).toBeNull();
    await pick(t("ui.model.main"), "llama");
    await waitFor(() => expect(saved(api)).toHaveLength(1));
    expect((saved(api)[0] as BotModels).main).toEqual(ref(2, "llama"));
  });

  it("the_drawer_offers_typing_a_name_too", async () => {
    setup({ main: null, fallbacks: [] }, true);
    fireEvent.click(
      await screen.findByRole("button", { name: t("ui.model.main") }),
    );
    fireEvent.click(await screen.findByText(t("ui.picker.manual")));
    expect(screen.getByLabelText(t("ui.model.name"))).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.model.cancelManual") }),
    );
    expect(screen.queryByLabelText(t("ui.model.name"))).toBeNull();
  });

  it("thinking_does_nothing_without_a_main_model", async () => {
    const api = setup({ main: null, fallbacks: [] });
    await screen.findByRole("button", { name: t("ui.model.main") });
    fireEvent.click(
      screen.getByRole("radio", { name: t("ui.model.thinkFast") }),
    );
    expect(saved(api)).toHaveLength(0);
  });

  it("re_rendering_with_new_initial_models_shows_them", async () => {
    fakeApi({ "GET /providers": { providers } });
    const { rerender } = render(
      <ModelCard id={5} initial={{ main: ref(1, "gpt-a"), fallbacks: [] }} />,
    );
    await screen.findByText(/api\.openai\.com/);
    rerender(
      <ModelCard id={5} initial={{ main: ref(2, "llama"), fallbacks: [] }} />,
    );
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: t("ui.model.main") }).textContent,
      ).toContain("llama"),
    );
  });
});
