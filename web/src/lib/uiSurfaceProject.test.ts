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

import fc from "fast-check";

// INV-ui-6
it("keeps the last payload for each independent action across revisions", () => {
  fc.assert(
    fc.property(
      fc.array(fc.tuple(fc.constantFrom("a", "b"), fc.integer()), {
        minLength: 1,
      }),
      (changes) => {
        const events: SurfaceEvent[] = [
          { seq: 1, kind: "ui.surface.created", body: { spec: sampleSpec(1) } },
        ];
        const expected = new Map<string, { value: number }>();
        for (const [action_id, value] of changes) {
          expected.set(action_id, { value });
          events.push({
            seq: events.length + 1,
            kind: "ui.action.recorded",
            body: {
              kind: "persist_state",
              surface_id: "loan-1",
              action_id,
              payload: { value },
            },
          });
        }
        events.push({
          seq: events.length + 1,
          kind: "ui.surface.updated",
          body: { spec: sampleSpec(2) },
        });
        expect(projectSurfacesFromEvents(events.reverse())[0]).toMatchObject({
          by_action: Object.fromEntries(expected),
        });
      },
    ),
  );
});
