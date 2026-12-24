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
import { APPS } from "./mcpApps";
import { SignInDialog } from "./SignInDialog";

beforeEach(() => stubBrowser(vi));
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const notion = server(4, "notion", {
  transport: "http",
  url: APPS[0].url,
  signed_in: true,
});

describe("connecting an app", () => {
  it("picks_an_app_goes_to_its_page_and_ends_with_the_bots", async () => {
    let done = false;
    const api = fakeApi({
      "GET /mcp": () => ({ servers: done ? [notion] : [] }),
      "GET /bots": { bots: [bot(7, "Ann")] },
      "POST /mcp/sign-in": { page: "https://a.example/ok", key: "k1" },
      "GET /mcp/sign-in/:key": () => ({ server: done ? 4 : null }),
      "POST /mcp/:id/test": { ok: true, tools: [{ name: "x" }] },
      "PUT /mcp/:id/bots": { bots: [7] },
    });
    render(<McpSection />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("mcp.connect") }),
    );
    fireEvent.click(
      screen.getByRole("button", {
        name: t("mcp.connectOne", { name: "Notion" }),
      }),
    );
    const go = await screen.findByRole("link", {
      name: t("mcp.signIn.open", { name: "Notion" }),
    });
    expect(go.getAttribute("href")).toBe("https://a.example/ok");
    expect(go.getAttribute("rel")).toContain("noopener");
    expect(api.called("POST /mcp/sign-in")[0].body).toEqual({
      name: "notion",
      url: APPS[0].url,
    });
    // coming back before it is done changes nothing
    fireEvent(window, new Event("focus"));
    await waitFor(() =>
      expect(api.called("GET /mcp/sign-in/:key").length).toBe(1),
    );
    expect(screen.queryByText(t("mcp.dialog.bots"))).toBeNull();
    done = true;
    fireEvent(window, new Event("focus"));
    expect(
      await screen.findByText(t("mcp.signIn.tools", { n: 1 })),
    ).toBeTruthy();
    fireEvent.click(await screen.findByRole("switch", { name: "Ann" }));
    await waitFor(() =>
      expect(api.called("PUT /mcp/:id/bots")[0].body).toEqual([7]),
    );
  });

  it("takes_the_address_when_anybot_is_on_another_computer", async () => {
    vi.stubGlobal("location", { ...window.location, hostname: "10.0.0.5" });
    let done = false;
    const api = fakeApi({
      "GET /mcp": { servers: [notion] },
      "POST /mcp/sign-in": { page: "https://a.example/ok", key: "k1" },
      "GET /mcp/sign-in/:key": { server: 4 },
      "POST /mcp/sign-in/back": () =>
        done
          ? notion
          : reply(404, { error: "", code: "mcp_sign_in_lost", params: {} }),
      "POST /mcp/:id/test": { ok: true, tools: [] },
    });
    render(
      <SignInDialog
        what={{ id: 4 }}
        label="Notion"
        bots={[]}
        onClose={vi.fn()}
      />,
    );
    const field = await screen.findByRole("textbox", {
      name: t("mcp.signIn.paste"),
    });
    fireEvent.change(field, { target: { value: "http://localhost:1/?x" } });
    const press = () =>
      fireEvent.click(
        screen.getByRole("button", { name: t("mcp.signIn.done") }),
      );
    press();
    expect(await screen.findByText(t("err.mcp_sign_in_lost"))).toBeTruthy();
    done = true;
    press();
    expect(
      await screen.findByText(t("mcp.signIn.ready", { name: "Notion" })),
    ).toBeTruthy();
    expect(api.called("POST /mcp/sign-in/back")[1].body).toEqual({
      url: "http://localhost:1/?x",
    });
  });

  it("offers_to_sign_in_when_a_server_asks_for_it_and_says_why_it_cannot", async () => {
    fakeApi({
      "GET /mcp": {
        servers: [
          server(2, "web", {
            transport: "http",
            url: "https://x.test/mcp",
            status: { state: "failed", tools: 0, code: "mcp_sign_in" },
          }),
        ],
      },
      "GET /bots": { bots: [] },
      "POST /mcp/sign-in": reply(502, { error: "", code: "mcp_no_sign_in" }),
    });
    render(<McpSection />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("mcp.signIn.go") }),
    );
    expect(await screen.findByText(t("err.mcp_no_sign_in"))).toBeTruthy();
  });
});
