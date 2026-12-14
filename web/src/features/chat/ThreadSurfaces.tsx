import { useEffect, useState } from "react";
import { type ProjectedSurface, uiSurfacesApi } from "../../lib/api/uiSurfaces";
import { freshId, onServerEvent } from "../../lib/eventStream";
import { saving } from "../../ui/toastStore";
import { UiSurfaceView } from "../../ui/UiSurfaceView";

export interface ThreadSurfacesProps {
  threadId: number | null;
}

/** Renders validated native UI surfaces persisted for the active chat thread (M4 U-5, U-6). */
export function ThreadSurfaces({ threadId }: ThreadSurfacesProps) {
  return threadId === null ? null : (
    <OpenSurfaces key={threadId} threadId={threadId} />
  );
}

function OpenSurfaces({ threadId }: { threadId: number }) {
  const [items, setItems] = useState<ProjectedSurface[]>([]);
  useEffect(() => {
    let version = 0;
    const refresh = () => {
      const request = ++version;
      void uiSurfacesApi
        .list(threadId)
        .then(({ surfaces }) => {
          if (request === version) setItems(surfaces);
        })
        .catch(() => {
          /* Keep the last complete projection during a disconnect. */
        });
    };
    const unsubscribe = onServerEvent((e) => {
      if (
        e.thread_id === threadId &&
        (e.kind.startsWith("ui.surface.") || e.kind === "ui.action.recorded")
      )
        refresh();
    });
    refresh();
    return () => {
      version++;
      unsubscribe();
    };
  }, [threadId]);
  if (!items.length) return null;

  return (
    <div className="ui-surf-stack" data-testid="thread-surfaces">
      {items.map((item) => (
        <UiSurfaceView
          key={`${item.surface.surface_id}-v${item.surface.revision}`}
          spec={item.surface}
          selection={item.state?.value}
          selections={item.by_action}
          fallbackText={item.surface.fallback_text}
          onAction={(actionId, payload) => {
            const client_action_id = freshId();
            void saving(() =>
              uiSurfacesApi.recordAction(threadId, item.surface.surface_id, {
                action_id: actionId,
                client_action_id,
                revision: item.surface.revision,
                payload,
              }),
            );
          }}
        />
      ))}
    </div>
  );
}
