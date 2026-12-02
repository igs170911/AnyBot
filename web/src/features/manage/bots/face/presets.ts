/** 我的風格: faces a person saved to reuse on another Bot (kept in this browser). */
import { type FaceData, normalizeFace } from "../../../../avatar/face";

export type Preset = { id: string; name: string; face: FaceData };

const KEY = "anybot.face.presets";

export function loadPresets(): Preset[] {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    if (!Array.isArray(raw)) return [];
    return raw.flatMap(
      (p: { id?: unknown; name?: unknown; face?: unknown }) => {
        const face = normalizeFace(p.face);
        return face && typeof p.id === "string" && typeof p.name === "string"
          ? [{ id: p.id, name: p.name, face }]
          : [];
      },
    );
  } catch {
    return [];
  }
}

function store(list: Preset[]): Preset[] {
  try {
    localStorage.setItem(KEY, JSON.stringify(list));
  } catch {
    // blocked storage: the list only lives until the page closes
  }
  return list;
}

/** A new id that no saved style has, even when two are saved in the same millisecond. */
function freshId(list: Preset[]): string {
  const taken = new Set(list.map((p) => p.id));
  let n = Date.now();
  while (taken.has(`p${n}`)) n += 1;
  return `p${n}`;
}

export function addPreset(face: FaceData): Preset[] {
  const list = loadPresets();
  const n = list.length + 1;
  return store([...list, { id: freshId(list), name: `我的風格 ${n}`, face }]);
}

export function removePreset(id: string): Preset[] {
  return store(loadPresets().filter((p) => p.id !== id));
}
