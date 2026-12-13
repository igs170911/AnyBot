import { describe, expect, it } from "vitest";
import {
  projectSurfacesFromEvents,
  type SurfaceEvent,
} from "./uiSurfaceProject";

function sampleSpec(revision: number) {
  return {
    schema_version: 1,
    surface_id: "loan-1",
    revision,
    title: `Loan v${revision}`,
    fallback_text: "Loan fallback",
    root: "root",
    nodes: [{ id: "root", type: "text", props: { text: `v${revision}` } }],
    actions: [{ id: "save", kind: "persist_state", label: "Save" }],
  };
}

// INV-ui-6
describe("projectSurfacesFromEvents (history/live parity)", () => {
  it("deduplicates repeated seqs, handles out-of-order events, and preserves state across updates", () => {
    const events: SurfaceEvent[] = [
      {
        seq: 3,
        kind: "ui.surface.updated",
        body: { surface_id: "loan-1", revision: 2, spec: sampleSpec(2) },
      },
      {
        seq: 1,
        kind: "ui.surface.created",
        body: { surface_id: "loan-1", revision: 1, spec: sampleSpec(1) },
      },
      {
        seq: 2,
        kind: "ui.action.recorded",
        body: {
          surface_id: "loan-1",
          kind: "persist_state",
          payload: { rate: 2.5 },
        },
      },
      // Duplicate seq on reconnect must be ignored
      {
        seq: 2,
        kind: "ui.action.recorded",
        body: {
          surface_id: "loan-1",
          kind: "persist_state",
          payload: { rate: 9.9 },
        },
      },
    ];

    const out = projectSurfacesFromEvents(events);
    expect(out).toHaveLength(1);
    expect(out[0]?.surface.revision).toBe(2);
    expect(out[0]?.state).toEqual({ rate: 2.5 });

    const afterRemove = projectSurfacesFromEvents([
      ...events,
      { seq: 4, kind: "ui.surface.removed", body: { surface_id: "loan-1" } },
    ]);
    expect(afterRemove).toHaveLength(0);
  });
});
