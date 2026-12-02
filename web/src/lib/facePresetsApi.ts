import type { FaceData } from "../avatar/face";
import { request } from "./request";

/** A 我的風格 row as the server returns it. */
export type PresetRow = { id: number; name: string; face: unknown };

export const facePresetsApi = {
  list: () =>
    request<{ presets: PresetRow[] }>("GET", "/face-presets").then(
      (r) => r.presets,
    ),
  create: (name: string, face: FaceData) =>
    request<PresetRow>("POST", "/face-presets", { name, face }),
  remove: (id: number) => request<unknown>("DELETE", `/face-presets/${id}`),
};
