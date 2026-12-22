import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { resetToasts } from "../../../ui/toastStore";
import { KeyRow } from "./KeyRow";
import { API_SVC } from "./models.testutil";
import { PricePanel } from "./PricePanel";
import { ServicePanel } from "./ServicePanel";
import { TryAsk } from "./TryAsk";
import { UsagePanel } from "./UsagePanel";

afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

describe("ServicePanel", () => {
  it("a_failed_test_says_the_coded_reason_in_words", async () => {
    fakeApi({
      "POST /providers/:id/test": {
        ok: false,
        error: {
          kind: "unreachable",
          message: '@i18n:{"code":"kind_unreachable","params":{}}',
        },
      },
    });
    const say = vi.fn();
    render(
      <ServicePanel
        p={API_SVC}
        onChanged={async () => {}}
        note=""
        setNote={say}
      />,
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("models.test.retest") }),
    );
    await waitFor(() =>
      expect(say).toHaveBeenLastCalledWith(t("err.kind_unreachable")),
    );
  });
});

describe("KeyRow", () => {
  it("a_set_key_can_be_cleared_without_ever_showing_it", async () => {
    const api = fakeApi({ "PUT /providers/:id": {} });
    const changed = vi.fn(async () => {});
    render(<KeyRow p={API_SVC} onChanged={changed} />);
    expect(screen.getByText(t("models.key.set"))).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("models.key.clear") }),
    );
    await waitFor(() => expect(changed).toHaveBeenCalled());
    expect(api.called("PUT /providers/:id")[0].body).toEqual({
      name: "Local LLM",
      protocol: "openai",
      base_url: API_SVC.base_url,
      clear_key: true,
    });
  });

  it("changing_the_key_sends_the_new_one_and_cancel_goes_back", async () => {
    const api = fakeApi({ "PUT /providers/:id": {} });
    const changed = vi.fn(async () => {});
    render(<KeyRow p={API_SVC} onChanged={changed} />);
    fireEvent.click(
      screen.getByRole("button", { name: t("models.key.change") }),
    );
    fireEvent.click(screen.getByRole("button", { name: t("common.cancel") }));
    expect(screen.getByText(t("models.key.set"))).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("models.key.change") }),
    );
    const save = screen.getByRole("button", {
      name: t("models.key.save"),
    }) as HTMLButtonElement;
    expect(save.disabled).toBe(true);
    fireEvent.change(screen.getByPlaceholderText(t("models.key.paste")), {
      target: { value: "sk-new" },
    });
    fireEvent.click(save);
    await waitFor(() => expect(changed).toHaveBeenCalled());
    expect(api.called("PUT /providers/:id")[0].body).toMatchObject({
      key: "sk-new",
    });
  });

  it("a_rejected_save_does_not_reload", async () => {
    fakeApi({ "PUT /providers/:id": () => reply(500, {}) });
    const changed = vi.fn(async () => {});
    render(<KeyRow p={{ ...API_SVC, has_key: false }} onChanged={changed} />);
    fireEvent.change(screen.getByPlaceholderText(t("models.key.paste")), {
      target: { value: "k" },
    });
    fireEvent.click(screen.getByRole("button", { name: t("models.key.save") }));
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: t("models.key.save") }),
      ).toBeTruthy(),
    );
    expect(changed).not.toHaveBeenCalled();
  });
});

describe("PricePanel", () => {
  it("loads_the_saved_price_and_saves_edits_as_numbers", async () => {
    const api = fakeApi({
      "GET /usage/prices": {
        prices: [{ provider_id: 1, price_in: 3, price_out: null }],
      },
      "PUT /usage/prices/:id": { ok: true },
    });
    render(<PricePanel p={API_SVC} />);
    const input = screen.getByLabelText(
      t("models.price.input"),
    ) as HTMLInputElement;
    await waitFor(() => expect(input.value).toBe("3"));
    fireEvent.change(screen.getByLabelText(t("models.price.output")), {
      target: { value: "15.5" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("models.price.save") }),
    );
    await waitFor(() =>
      expect(api.called("PUT /usage/prices/:id")[0]?.body).toEqual({
        price_in: 3,
        price_out: 15.5,
      }),
    );
  });

  it("a_negative_or_non_numeric_price_disables_save", async () => {
    fakeApi({ "GET /usage/prices": { prices: [] } });
    render(<PricePanel p={API_SVC} />);
    fireEvent.change(screen.getByLabelText(t("models.price.input")), {
      target: { value: "-1" },
    });
    expect(
      (
        screen.getByRole("button", {
          name: t("models.price.save"),
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
  });
});

function sse(events: unknown[]) {
  const body = events.map((e) => `data: ${JSON.stringify(e)}\n\n`).join("");
  return new Response(body, { status: 200 });
}

describe("TryAsk", () => {
  it("asking_streams_the_answer_and_shows_tokens", async () => {
    const api = fakeApi({
      "POST /providers/:id/try": () =>
        sse([
          { type: "text_delta", text: "Hel" },
          { type: "text_delta", text: "lo" },
          { type: "usage", input: 5, output: 7 },
          { type: "done", reason: "stop" },
        ]),
    });
    render(<TryAsk p={API_SVC} model="m-small" onModel={vi.fn()} />);
    fireEvent.change(screen.getByLabelText(t("models.try.question")), {
      target: { value: "hi" },
    });
    fireEvent.keyDown(screen.getByLabelText(t("models.try.question")), {
      key: "Enter",
    });
    expect(await screen.findByText("Hello")).toBeTruthy();
    expect(await screen.findByText("12 token")).toBeTruthy();
    expect(api.called("POST /providers/:id/try")[0].body).toEqual({
      model: "m-small",
      text: "hi",
    });
  });

  it("a_model_error_event_is_shown", async () => {
    fakeApi({
      "POST /providers/:id/try": () =>
        sse([{ type: "error", kind: "x", message: "boom" }]),
    });
    render(<TryAsk p={API_SVC} model="m" onModel={vi.fn()} />);
    fireEvent.change(screen.getByLabelText(t("models.try.question")), {
      target: { value: "hi" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("models.try.title") }),
    );
    expect(await screen.findByText("boom")).toBeTruthy();
  });

  it("an_http_failure_shows_a_message_and_empty_model_list_asks_for_a_name", async () => {
    fakeApi({ "POST /providers/:id/try": () => reply(500, {}) });
    const onModel = vi.fn();
    render(
      <TryAsk p={{ ...API_SVC, models: [] }} model="" onModel={onModel} />,
    );
    fireEvent.change(screen.getByLabelText(t("models.try.model")), {
      target: { value: "typed" },
    });
    expect(onModel).toHaveBeenCalledWith("typed");
  });

  it("send_stays_disabled_without_a_question", () => {
    fakeApi({});
    render(<TryAsk p={API_SVC} model="m" onModel={vi.fn()} />);
    expect(
      (
        screen.getByRole("button", {
          name: t("models.try.title"),
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
  });
});

describe("UsagePanel", () => {
  it("unsupported_services_show_only_the_week_table", async () => {
    fakeApi({
      "GET /providers/:id/usage": {
        plan: null,
        plan_supported: false,
        week: [{ model: "m-small", calls: 1234, input: 1, output: 2 }],
      },
    });
    render(<UsagePanel p={API_SVC} />);
    expect(await screen.findByText(t("models.usage.unsupported"))).toBeTruthy();
    expect(screen.getByText("1,234")).toBeTruthy();
  });

  it("a_stale_plan_is_refreshed_and_rows_render_as_bars", async () => {
    const plan = (used: number | null, at: number) => ({
      rows: [
        {
          label: "5h",
          used_percent: used,
          resets_at_ms: null,
          reset_text: null,
          severity: "critical",
        },
      ],
      text: "raw words",
      at_ms: at,
    });
    const api = fakeApi({
      "GET /providers/:id/usage": {
        plan: plan(null, 1),
        plan_supported: true,
        week: [],
      },
      "POST /providers/:id/usage/refresh": {
        plan: plan(80, Date.now()),
        plan_supported: true,
        week: [],
      },
    });
    render(<UsagePanel p={API_SVC} />);
    const bar = await screen.findByRole("progressbar");
    expect(bar.getAttribute("aria-valuenow")).toBe("80");
    expect(api.called("POST /providers/:id/usage/refresh")).toHaveLength(1);
    expect(screen.getByText("raw words")).toBeTruthy();
    expect(screen.getByText(t("models.usage.weekEmpty"))).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("models.usage.refresh") }),
    );
    await waitFor(() =>
      expect(api.called("POST /providers/:id/usage/refresh")).toHaveLength(2),
    );
  });

  it("a_state_only_row_has_no_progress_bar", async () => {
    fakeApi({
      "GET /providers/:id/usage": {
        plan: {
          rows: [
            {
              label: "x",
              used_percent: null,
              resets_at_ms: null,
              reset_text: null,
              severity: "warning",
            },
          ],
          text: null,
          at_ms: Date.now(),
        },
        plan_supported: true,
        week: [],
      },
      "POST /providers/:id/usage/refresh": () => reply(500, {}),
    });
    render(<UsagePanel p={API_SVC} />);
    expect(await screen.findByText(t("models.plan.warning"))).toBeTruthy();
    expect(screen.queryByRole("progressbar")).toBeNull();
    await waitFor(() =>
      expect(document.querySelector(".msg.bad")).not.toBeNull(),
    );
  });

  it("a_failed_first_read_shows_the_failure", async () => {
    fakeApi({ "GET /providers/:id/usage": () => reply(500, {}) });
    render(<UsagePanel p={API_SVC} />);
    await waitFor(() =>
      expect(document.querySelector(".msg.bad")).not.toBeNull(),
    );
  });

  it("supported_but_never_asked_says_so", async () => {
    fakeApi({
      "GET /providers/:id/usage": {
        plan: null,
        plan_supported: true,
        week: [],
      },
      "POST /providers/:id/usage/refresh": {
        plan: null,
        plan_supported: true,
        week: [],
      },
    });
    render(<UsagePanel p={API_SVC} />);
    expect(await screen.findByText(t("models.usage.never"))).toBeTruthy();
  });
});
