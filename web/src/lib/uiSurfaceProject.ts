import type { ProjectedSurface } from "./api/uiSurfaces";
import { validateSurfaceClient } from "./uiSurface";

export interface SurfaceEvent {
  seq: number;
  kind: string;
  body: Record<string, unknown>;
}

/**
 * Pure deterministic reducer that projects UI surfaces from thread events
 * with seq deduplication and out-of-order protection (M4 U-5, INV-ui-6).
 * Matches server-side `crates/server/src/api/ui_surfaces.rs::project`.
 */
export function projectSurfacesFromEvents(
  events: readonly SurfaceEvent[],
): ProjectedSurface[] {
  const ordered = [...events].sort((a, b) => a.seq - b.seq);
  const seenSeq = new Set<number>();
  const map = new Map<string, ProjectedSurface>();

  for (const ev of ordered) {
    if (seenSeq.has(ev.seq)) continue;
    seenSeq.add(ev.seq);

    if (ev.kind === "ui.surface.created" || ev.kind === "ui.surface.updated") {
      const parsed = validateSurfaceClient(ev.body.spec);
      if (!parsed) continue;
      const prev = map.get(parsed.surface_id);
      map.set(parsed.surface_id, {
        surface: parsed,
        by_action: prev?.by_action ?? {},
        state: prev ? prev.state : {},
      });
    } else if (ev.kind === "ui.surface.removed") {
      const id = ev.body.surface_id;
      if (typeof id === "string") map.delete(id);
    } else if (ev.kind === "ui.action.recorded") {
      const id = ev.body.surface_id;
      if (typeof id !== "string") continue;
      const entry = map.get(id);
      if (!entry) continue;
      if (
        ev.body.kind === "persist_state" &&
        ev.body.payload &&
        typeof ev.body.payload === "object" &&
        !Array.isArray(ev.body.payload)
      ) {
        entry.state = ev.body.payload as Record<string, unknown>;
        if (typeof ev.body.action_id === "string")
          entry.by_action = {
            ...entry.by_action,
            [ev.body.action_id]: entry.state,
          };
      }
    }
  }

  return Array.from(map.values()).sort((a, b) =>
    a.surface.surface_id.localeCompare(b.surface.surface_id),
  );
}
