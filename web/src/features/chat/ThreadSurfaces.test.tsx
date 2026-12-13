import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { uiSurfacesApi } from "../../lib/api/uiSurfaces";
import { ThreadSurfaces } from "./ThreadSurfaces";

describe("ThreadSurfaces", () => {
  it("loads thread surfaces and dispatches recorded actions", async () => {
    const listSpy = vi.spyOn(uiSurfacesApi, "list").mockResolvedValue({
      surfaces: [
        {
          surface: {
            schema_version: 1,
            surface_id: "plan-cmp",
            revision: 2,
            title: "Plan Comparison",
            fallback_text: "A vs B",
            root: "root",
            nodes: [
              {
                id: "root",
                type: "choice",
                props: { action_id: "pick", options: ["Plan A", "Plan B"] },
              },
            ],
          },
          state: {},
        },
      ],
    });
    const actionSpy = vi
      .spyOn(uiSurfacesApi, "recordAction")
      .mockResolvedValue({ seq: 10, recorded: true, kind: "persist_state" });

    render(<ThreadSurfaces threadId={7} />);

    await waitFor(() => {
      expect(screen.getByTestId("ui-surface-plan-cmp")).toBeTruthy();
    });

    fireEvent.click(screen.getByRole("button", { name: "Plan A" }));
    expect(actionSpy).toHaveBeenCalledWith(7, "plan-cmp", {
      action_id: "pick",
      client_action_id: expect.any(String),
      revision: 2,
      payload: { value: "Plan A" },
    });

    fireEvent.click(screen.getByRole("button", { name: "Plan B" }));
    expect(actionSpy.mock.calls[1]?.[2].client_action_id).not.toBe(
      actionSpy.mock.calls[0]?.[2].client_action_id,
    );
    listSpy.mockRestore();
    actionSpy.mockRestore();
  });
});

it("refreshes the open conversation when a surface arrives and clears it on navigation", async () => {
  const { act } = await import("@testing-library/react");
  const events = await import("../../lib/eventStream");
  let emit: Parameters<typeof events.onServerEvent>[0] | undefined;
  const listener = vi
    .spyOn(events, "onServerEvent")
    .mockImplementation((fn) => {
      emit = fn;
      return () => {
        emit = undefined;
      };
    });
  const list = vi
    .spyOn(uiSurfacesApi, "list")
    .mockResolvedValue({ surfaces: [] });
  try {
    const { rerender } = render(<ThreadSurfaces threadId={7} />);
    const update = (thread_id: number) =>
      emit?.({
        seq: 1,
        at_ms: 1,
        kind: "ui.surface.created",
        actor: "bot",
        client_id: null,
        thread_id,
        turn_id: null,
        bot_id: 1,
        body: {},
      });
    await act(async () => update(8));
    expect(list).toHaveBeenCalledTimes(1);
    list.mockResolvedValueOnce({
      surfaces: [
        {
          surface: {
            schema_version: 1,
            surface_id: "live",
            revision: 1,
            title: "Live",
            fallback_text: "Summary",
            root: "r",
            nodes: [{ id: "r", type: "text", props: { text: "Ready" } }],
          },
          state: {},
        },
      ],
    });
    await act(async () => update(7));
    expect(screen.getByText("Live")).toBeTruthy();
    rerender(<ThreadSurfaces threadId={8} />);
    expect(screen.queryByText("Live")).toBeNull();
  } finally {
    listener.mockRestore();
    list.mockRestore();
  }
});
