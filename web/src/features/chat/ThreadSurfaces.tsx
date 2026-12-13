import { useEffect, useState } from "react";
import { type ProjectedSurface, uiSurfacesApi } from "../../lib/api/uiSurfaces";
import { UiSurfaceView } from "../../ui/UiSurfaceView";

export interface ThreadSurfacesProps {
  threadId: number | null;
}

/** Renders validated native UI surfaces persisted for the active chat thread (M4 U-5, U-6). */
export function ThreadSurfaces({ threadId }: ThreadSurfacesProps) {
  const [items, setItems] = useState<ProjectedSurface[]>([]);

  useEffect(() => {
    if (threadId === null) {
      setItems([]);
      return;
    }
    let cancelled = false;
    void uiSurfacesApi
      .list(threadId)
      .then((res) => {
        if (!cancelled) setItems(res.surfaces ?? []);
      })
      .catch(() => {
        if (!cancelled) setItems([]);
      });
    return () => {
      cancelled = true;
    };
  }, [threadId]);

  if (threadId === null || items.length === 0) {
    return null;
  }

  return (
    <div className="ui-surf-stack" data-testid="thread-surfaces">
      {items.map((item) => (
        <UiSurfaceView
          key={`${item.surface.surface_id}-v${item.surface.revision}`}
          spec={item.surface}
          fallbackText={item.surface.fallback_text}
          onAction={(actionId, payload) => {
            void uiSurfacesApi
              .recordAction(threadId, item.surface.surface_id, {
                action_id: actionId,
                revision: item.surface.revision,
                payload,
              })
              .catch(() => {});
          }}
        />
      ))}
    </div>
  );
}
