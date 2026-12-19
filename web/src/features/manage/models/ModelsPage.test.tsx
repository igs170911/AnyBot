import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import type { Provider } from "../../../lib/api";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { resetToasts } from "../../../ui/toastStore";
import { ModelsPage } from "./ModelsPage";
import { AGENT_SVC, API_SVC, PANEL_ROUTES } from "./models.testutil";

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const list = (...p: Provider[]) => ({ providers: p });

describe("ModelsPage list", () => {
  it("empty_list_shows_the_empty_note", async () => {
    fakeApi({ "GET /providers": list() });
    render(<ModelsPage />);
    expect(await screen.findByText(t("models.empty"))).toBeTruthy();
  });

  it("a_failed_load_shows_the_server_message", async () => {
    let fail = true;
    fakeApi({
      "GET /providers": () => (fail ? reply(500, {}) : list()),
    });
    render(<ModelsPage />);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(await screen.findByRole("alert")).toBeTruthy();
    fail = false;
    fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
    expect(await screen.findByText(t("models.empty"))).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("rows_show_status_and_detail_and_open_on_click", async () => {
    fakeApi({
      "GET /providers": list(API_SVC, AGENT_SVC),
      ...PANEL_ROUTES,
    });
    render(<ModelsPage />);
    expect(await screen.findByText("Local LLM")).toBeTruthy();
    expect(screen.getByText(/10\.0\.0\.5:8080/)).toBeTruthy();
    expect(screen.getByText(/week 30%/)).toBeTruthy();
    expect(screen.queryByLabelText(t("models.test.title"))).toBeNull();
    fireEvent.click(screen.getByText("Local LLM"));
    expect(await screen.findByLabelText(t("models.test.title"))).toBeTruthy();
    fireEvent.click(screen.getByText("Local LLM"));
    expect(screen.queryByLabelText(t("models.test.title"))).toBeNull();
  });

  it("the_sub_route_opens_that_service_at_once", async () => {
    fakeApi({ "GET /providers": list(API_SVC, AGENT_SVC), ...PANEL_ROUTES });
    render(<ModelsPage sub="2" />);
    expect(await screen.findByLabelText(t("models.test.title"))).toBeTruthy();
    expect(
      screen.getByText(t("models.test.viaAll"), { exact: false }),
    ).toBeTruthy();
  });

  it("add_service_button_opens_the_dialog_and_cancel_closes_it", async () => {
    fakeApi({
      "GET /providers": list(),
      "GET /providers/templates": { templates: [], agents: [] },
    });
    render(<ModelsPage />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("models.addService") }),
    );
    expect(await screen.findByRole("dialog")).toBeTruthy();
    fireEvent.click(screen.getByText(t("common.cancel")));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });
});

describe("ServiceRow actions", () => {
  it("delete_asks_first_then_calls_delete_and_reloads", async () => {
    const api = fakeApi({
      "GET /providers": list(API_SVC),
      "DELETE /providers/:id": { ok: true },
      ...PANEL_ROUTES,
    });
    render(<ModelsPage sub="1" />);
    fireEvent.click(await screen.findByLabelText(t("models.row.more")));
    fireEvent.click(screen.getByRole("menuitem"));
    expect(api.called("DELETE /providers/:id")).toHaveLength(0);
    fireEvent.click(
      within(screen.getByRole("dialog")).getByText(t("models.row.delete")),
    );
    await waitFor(() =>
      expect(api.called("DELETE /providers/:id")[0]?.path).toBe("/providers/1"),
    );
  });

  it("declining_the_confirmation_deletes_nothing", async () => {
    const api = fakeApi({ "GET /providers": list(API_SVC), ...PANEL_ROUTES });
    render(<ModelsPage sub="1" />);
    fireEvent.click(await screen.findByLabelText(t("models.row.more")));
    fireEvent.click(screen.getByRole("menuitem"));
    fireEvent.click(screen.getByText(t("common.cancel")));
    expect(api.called("DELETE /providers/:id")).toHaveLength(0);
  });

  it("a_failed_delete_shows_the_reason_in_the_test_card", async () => {
    fakeApi({
      "GET /providers": list({
        ...API_SVC,
        last_test_ok: false,
        test_message: "x",
      }),
      "DELETE /providers/:id": () => reply(409, { error: "in use" }),
      ...PANEL_ROUTES,
    });
    render(<ModelsPage sub="1" />);
    fireEvent.click(await screen.findByLabelText(t("models.row.more")));
    fireEvent.click(screen.getByRole("menuitem"));
    fireEvent.click(
      within(screen.getByRole("dialog")).getByText(t("models.row.delete")),
    );
    await waitFor(() =>
      expect(document.querySelector(".test-why")?.textContent).toBeTruthy(),
    );
  });

  it("the_menu_closes_on_escape_and_on_outside_click", async () => {
    fakeApi({ "GET /providers": list(API_SVC), ...PANEL_ROUTES });
    render(<ModelsPage sub="1" />);
    const more = await screen.findByLabelText(t("models.row.more"));
    fireEvent.click(more);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    fireEvent.click(more);
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("retest_of_an_api_service_posts_test_and_shows_just_now", async () => {
    const api = fakeApi({
      "GET /providers": list({ ...API_SVC, last_test_ok: false }),
      "POST /providers/:id/test": {
        ok: false,
        error: { kind: "x", message: "refused" },
      },
      ...PANEL_ROUTES,
    });
    render(<ModelsPage sub="1" />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("models.test.retest") }),
    );
    expect(await screen.findByText("refused")).toBeTruthy();
    expect(api.called("POST /providers/:id/test")).toHaveLength(1);
    expect(screen.getByText(t("models.test.justNow"))).toBeTruthy();
  });

  it("retest_of_an_agent_shows_its_message_when_not_ok", async () => {
    fakeApi({
      "GET /providers": list({ ...AGENT_SVC, test_state: "login" }),
      "POST /providers/:id/test": {
        state: "login",
        level: "C",
        agent: null,
        message: "please sign in",
      },
      ...PANEL_ROUTES,
    });
    render(<ModelsPage sub="2" />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("models.test.retest") }),
    );
    expect(await screen.findByText("please sign in")).toBeTruthy();
  });

  it("a_failing_retest_request_shows_a_failure_note", async () => {
    fakeApi({
      "GET /providers": list({ ...API_SVC, last_test_ok: false }),
      "POST /providers/:id/test": () => reply(502, {}),
      ...PANEL_ROUTES,
    });
    render(<ModelsPage sub="1" />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("models.test.retest") }),
    );
    await waitFor(() =>
      expect(document.querySelector(".test-why")).not.toBeNull(),
    );
  });

  it("picking_a_model_chip_marks_it_current", async () => {
    fakeApi({ "GET /providers": list(API_SVC), ...PANEL_ROUTES });
    render(<ModelsPage sub="1" />);
    const big = await screen.findByRole("button", { name: /m-big/ });
    expect(big.getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(big);
    expect(big.getAttribute("aria-pressed")).toBe("true");
  });
});
