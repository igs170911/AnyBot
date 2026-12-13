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
      revision: 2,
      payload: { value: "Plan A" },
    });

    listSpy.mockRestore();
    actionSpy.mockRestore();
  });
});
