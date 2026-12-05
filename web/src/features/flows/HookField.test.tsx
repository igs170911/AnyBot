import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { FlowNode } from "../../lib/api/flows";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { cardText } from "./cardText";
import { Inspector } from "./Inspector";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const hookNode: FlowNode = {
  id: 1,
  x: 0,
  y: 0,
  type: "trigger",
  on: "webhook",
};

const props = (node: FlowNode) => ({
  flowId: 3,
  node,
  bots: [],
  providers: [],
  patch: vi.fn(),
  duplicate: vi.fn(),
  remove: vi.fn(),
  close: vi.fn(),
});

describe("webhook trigger", () => {
  // FR-wf-4
  it("shows the address and password, copies them, and makes a new password", async () => {
    let n = 0;
    const api = fakeApi({
      "GET /flows/:id/hook": {
        url: "http://10.0.0.5:7700/hooks/3",
        token: "a".repeat(32),
      },
      "POST /flows/:id/hook": () => {
        n += 1;
        return { url: "http://10.0.0.5:7700/hooks/3", token: "b".repeat(32) };
      },
    });
    const writeText = vi.fn().mockResolvedValue(undefined);
    vi.stubGlobal("isSecureContext", true);
    vi.stubGlobal("navigator", { clipboard: { writeText } });
    render(<Inspector {...props(hookNode)} />);
    const url = await screen.findByRole("textbox", {
      name: /呼叫這個網址就執行/,
    });
    expect((url as HTMLInputElement).value).toBe(
      "http://10.0.0.5:7700/hooks/3",
    );
    fireEvent.click(screen.getByRole("button", { name: "複製密碼" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("a".repeat(32)));
    fireEvent.click(screen.getByRole("button", { name: "換一組" }));
    await waitFor(() =>
      expect(
        (
          screen.getByRole("textbox", {
            name: "Authorization: Bearer",
          }) as HTMLInputElement
        ).value,
      ).toBe("b".repeat(32)),
    );
    expect(n).toBe(1);
    expect(api.called("GET /flows/:id/hook")[0].path).toContain("/flows/3/");
  });

  it("says so when the address cannot be had, and tries again", async () => {
    const api = fakeApi({ "GET /flows/:id/hook": reply(500) });
    render(<Inspector {...props(hookNode)} />);
    await screen.findByText("拿不到網址和密碼");
    api.on("GET /flows/:id/hook", { url: "u", token: "t".repeat(32) });
    fireEvent.click(screen.getByRole("button", { name: "重試" }));
    await waitFor(() =>
      expect(screen.getByRole("textbox", { name: "Authorization: Bearer" })),
    );
  });

  it("a manual trigger has no address, and the card names its kind", () => {
    fakeApi({});
    render(<Inspector {...props({ id: 1, x: 0, y: 0, type: "trigger" })} />);
    expect(screen.queryByText("換一組")).toBeNull();
    expect(cardText(hookNode, []).title).toBe("Webhook");
    expect(cardText({ ...hookNode, on: "schedule" }, []).title).toBe("定時");
  });
});
