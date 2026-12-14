import { request } from "../request";
import type { UiSurfaceSpec } from "../uiSurface";

export interface ProjectedSurface {
  surface: UiSurfaceSpec;
  by_action?: Record<string, Record<string, unknown>>;
  state: Record<string, unknown>;
}

export interface SurfaceActionRequest {
  action_id: string;
  client_action_id?: string;
  revision: number;
  payload?: Record<string, unknown>;
  confirmed?: boolean;
}

export const uiSurfacesApi = {
  list(threadId: number): Promise<{ surfaces: ProjectedSurface[] }> {
    return request("GET", `/threads/${threadId}/surfaces`);
  },

  upsert(
    threadId: number,
    spec: UiSurfaceSpec,
  ): Promise<{ seq: number; surface: UiSurfaceSpec }> {
    return request("POST", `/threads/${threadId}/surfaces`, spec);
  },

  remove(
    threadId: number,
    surfaceId: string,
  ): Promise<{ seq: number; removed: boolean }> {
    return request(
      "DELETE",
      `/threads/${threadId}/surfaces/${encodeURIComponent(surfaceId)}`,
    );
  },

  recordAction(
    threadId: number,
    surfaceId: string,
    body: SurfaceActionRequest,
  ): Promise<{ seq: number; recorded: boolean; kind: string }> {
    return request(
      "POST",
      `/threads/${threadId}/surfaces/${encodeURIComponent(surfaceId)}/actions`,
      body,
    );
  },
};
