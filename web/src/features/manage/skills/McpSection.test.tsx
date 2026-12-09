import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { resetToasts } from "../../../ui/toastStore";
import { McpSection } from "./McpSection";
import { bot, server, stubBrowser } from "./mcp.testutil";

beforeEach(() => stubBrowser(vi));
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const servers = [
  server(1, "git", {
    bots: [7],
    status: { state: "connected", tools: 3 },
  }),
  server(2, "web", {
    transport: "http",
    url: "https://x.test/mcp",
    args: [],
    enabled: false,
    status: { state: "failed", tools: 0, code: "mcp_timeout" },
  }),
  server(3, "new"),
];
const routes = (list = servers) => ({
  "GET /mcp": { servers: list },
  "GET /bots": { bots: [bot(7, "Ann")] },
});

describe("McpSection", () => {
  it("lists_each_server_with_its_way_in_its_status_and_its_bots", async () => {
    fakeApi(routes());
    render(<McpSection />);
    expect(await screen.findByText("git")).toBeTruthy();
    expect(screen.getAllByText(/\/bin\/fake --quiet/)).toHaveLength(2);
    expect(screen.getByText(/https:\/\/x\.test\/mcp/)).toBeTruthy();
    expect(screen.getByText(t("mcp.tools", { n: 3 }))).toBeTruthy();
    expect(screen.getByText(t("err.mcp_timeout"))).toBeTruthy();
    expect(screen.getByText(t("mcp.idle"))).toBeTruthy();
    expect(screen.getByText(/Ann/)).toBeTruthy();
    expect(screen.getAllByText(new RegExp(t("mcp.noBots")))).toHaveLength(2);
  });

  it("an_empty_list_says_what_this_is_for_and_offers_to_add", async () => {
    fakeApi(routes([]));
    render(<McpSection />);
    expect(await screen.findByText(t("mcp.empty"))).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("mcp.add") }));
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it("the_switch_turns_a_server_off_and_reloads", async () => {
    const api = fakeApi({
      ...routes(),
      "PATCH /mcp/:id": servers[0],
    });
    render(<McpSection />);
    fireEvent.click(
      await screen.findByRole("switch", { name: t("mcp.on", { name: "git" }) }),
    );
    await waitFor(() => expect(api.called("PATCH /mcp/:id")).toHaveLength(1));
    expect(api.called("PATCH /mcp/:id")[0].body).toEqual({ enabled: false });
  });

  // a read-only tool is tagged, the others are not
  it("testing_a_connection_lists_the_tools_and_tags_the_read_only_ones", async () => {
    const api = fakeApi({
      ...routes(),
      "POST /mcp/:id/test": {
        ok: true,
        tools: [
          { name: "echo", description: "say it back", read_only: true },
          { name: "write", description: "change a file", read_only: false },
        ],
      },
    });
    render(<McpSection />);
    await screen.findByText("git");
    fireEvent.click(
      screen.getAllByRole("button", { name: t("common.more") })[0],
    );
    fireEvent.click(screen.getByRole("menuitem", { name: t("mcp.test") }));
    expect(await screen.findByText("echo")).toBeTruthy();
    expect(screen.getByText("say it back")).toBeTruthy();
    expect(screen.getAllByText(t("mcp.readOnly"))).toHaveLength(1);
    expect(api.called("POST /mcp/:id/test")).toHaveLength(1);
  });

  it("a_failed_test_shows_the_reason_instead_of_tools", async () => {
    fakeApi({
      ...routes(),
      "POST /mcp/:id/test": () =>
        reply(502, { error: "x", code: "mcp_timeout", params: {} }),
    });
    render(<McpSection />);
    await screen.findByText("git");
    fireEvent.click(
      screen.getAllByRole("button", { name: t("common.more") })[0],
    );
    fireEvent.click(screen.getByRole("menuitem", { name: t("mcp.test") }));
    expect(
      await screen.findByText(
        t("mcp.testFailed", { reason: t("err.mcp_timeout") }),
      ),
    ).toBeTruthy();
  });

  it("deleting_asks_first_then_removes_the_server_and_its_secrets", async () => {
    const api = fakeApi({
      "GET /mcp": {
        servers: [server(1, "git", { env: { K: { secret: 5 } } })],
      },
      "GET /bots": { bots: [] },
      "DELETE /mcp/:id": { ok: true },
      "DELETE /secrets/:id": null,
    });
    render(<McpSection />);
    await screen.findByText("git");
    fireEvent.click(screen.getByRole("button", { name: t("common.more") }));
    fireEvent.click(screen.getByRole("menuitem", { name: t("mcp.delete") }));
    expect(api.called("DELETE /mcp/:id")).toHaveLength(0);
    fireEvent.click(
      screen
        .getAllByRole("button", { name: t("mcp.delete") })
        .at(-1) as HTMLElement,
    );
    await waitFor(() =>
      expect(api.called("DELETE /secrets/:id")).toHaveLength(1),
    );
    expect(api.called("DELETE /mcp/:id")).toHaveLength(1);
  });
});
