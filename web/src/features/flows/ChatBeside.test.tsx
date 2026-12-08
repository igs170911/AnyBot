import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { canvasBeside } from "../../lib/flowBeside";
import { ChatBeside, openChatBeside } from "./ChatBeside";

afterEach(() => {
  window.location.hash = "";
});

describe("ChatBeside", () => {
  // FR-wf-22, ui-v9-auto-flow
  it("shows the Bot's chat with its name and a close, and says which workflow is open", () => {
    const close = vi.fn();
    const { unmount } = render(
      <ChatBeside
        flow={3}
        bot={bot(2, { name: "寫作夥伴" })}
        thread={9}
        chat={(b, t) => <p>{`chat ${b.id}/${t}`}</p>}
        close={close}
      />,
    );
    expect(screen.getByText("寫作夥伴")).toBeTruthy();
    expect(screen.getByText("chat 2/9")).toBeTruthy();
    expect(canvasBeside()).toBe(3);
    fireEvent.click(screen.getByRole("button", { name: "關閉" }));
    expect(close).toHaveBeenCalled();
    unmount();
    expect(canvasBeside()).toBeNull();
  });

  // FR-wf-1: 聊天 opens the Bot this device opened last, in its latest conversation
  it("聊天 opens the last Bot's latest conversation beside the canvas", async () => {
    fakeApi({
      "GET /settings/:key": { key: "device.last_bot", value: 2 },
      "GET /bots/:id/thread": { id: 9 },
    });
    await openChatBeside(3, [bot(1), bot(2)]);
    await waitFor(() =>
      expect(window.location.hash).toBe("#/automation/3/chat/2/9"),
    );
  });
});
