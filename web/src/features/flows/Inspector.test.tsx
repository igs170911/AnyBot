import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { FlowNode } from "../../lib/api/flows";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { Inspector } from "./Inspector";

afterEach(cleanup);

const bots = [{ id: 4, name: "研究助理", kind: "bot" }] as never;
const props = (node: FlowNode) => ({
  flowId: 3,
  node,
  bots,
  providers: [],
  patch: vi.fn(),
  duplicate: vi.fn(),
  remove: vi.fn(),
  close: vi.fn(),
});

describe("card settings", () => {
  // FR-wf-5, FR-wf-10
  it("a Bot card edits its task and tries the step, linking to the conversation", async () => {
    const api = fakeApi({
      "POST /flows/:id/nodes/:node/try": { output: "找到 5 則", thread_id: 12 },
    });
    const p = props({
      id: 2,
      x: 0,
      y: 0,
      type: "bot",
      bot: 4,
      task: "找新聞",
      files: false,
    });
    render(<Inspector {...p} />);
    fireEvent.change(screen.getByRole("textbox", { name: "要做什麼" }), {
      target: { value: "找 5 則" },
    });
    expect(p.patch).toHaveBeenCalledWith({ task: "找 5 則" });
    fireEvent.click(screen.getByRole("switch", { name: "要交檔案" }));
    expect(p.patch).toHaveBeenCalledWith({ files: true });
    fireEvent.click(screen.getByRole("button", { name: "試跑這一步" }));
    await waitFor(() => expect(screen.getByText("找到 5 則")).toBeTruthy());
    expect(api.called("POST /flows/:id/nodes/:node/try")[0].url.pathname).toBe(
      "/api/flows/3/nodes/2/try",
    );
    expect(
      screen.getByRole("link", { name: "打開對話" }).getAttribute("href"),
    ).toBe("#/chat/4/12");
    fireEvent.click(screen.getByRole("button", { name: "複製" }));
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    expect(p.duplicate).toHaveBeenCalled();
    expect(p.remove).toHaveBeenCalled();
  });

  // FR-wf-7, FR-wf-9, FR-wf-4
  it("a condition switches to a model judge; an output picks where; the trigger cannot be removed", () => {
    const c = props({
      id: 2,
      x: 0,
      y: 0,
      type: "check",
      judge: { by: "bot", bot: 4 },
      condition: "",
    });
    render(<Inspector {...c} />);
    fireEvent.click(screen.getByRole("radio", { name: "模型" }));
    expect(c.patch).toHaveBeenCalledWith({
      judge: { by: "model", provider_id: 0, model: "" },
    });
    cleanup();
    const o = props({
      id: 5,
      x: 0,
      y: 0,
      type: "output",
      bot: null,
      notify: false,
      save: false,
      text: "",
    });
    render(<Inspector {...o} />);
    fireEvent.click(screen.getByRole("switch", { name: "通知你" }));
    expect(o.patch).toHaveBeenCalledWith({ notify: true });
    expect(screen.queryByRole("button", { name: "試跑這一步" })).toBeNull();
    cleanup();
    render(
      <Inspector
        {...props({ id: 1, x: 0, y: 0, type: "trigger", on: "manual" })}
      />,
    );
    expect(screen.queryByRole("button", { name: "刪除" })).toBeNull();
  });
});
