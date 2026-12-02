/** 我的風格: faces a person saved to reuse on another Bot (kept on the server, same on every device). */
import { type FaceData, normalizeFace } from "../../../../avatar/face";
import { t } from "../../../../i18n";
import { facePresetsApi, type PresetRow } from "../../../../lib/facePresetsApi";

export type Preset = { id: number; name: string; face: FaceData };

/** The key older versions kept the list under, in this browser only. */
export const LEGACY_KEY = "anybot.face.presets";

function toPreset(row: PresetRow): Preset | null {
  const face = normalizeFace(row.face);
  return face ? { id: row.id, name: row.name, face } : null;
}

export async function loadPresets(): Promise<Preset[]> {
  await importLegacy();
  const rows = await facePresetsApi.list();
  return rows.flatMap((r) => toPreset(r) ?? []);
}

/** Save `face` as 「我的風格 N」, N being the list length plus one. */
export async function addPreset(face: FaceData): Promise<Preset[]> {
  const list = await loadPresets();
  const name = t("facePresets.name", { n: list.length + 1 });
  const row = await facePresetsApi.create(name, face);
  const made = toPreset(row);
  return made ? [...list, made] : list;
}

export async function removePreset(id: number): Promise<Preset[]> {
  await facePresetsApi.remove(id);
  return loadPresets();
}

/** Styles saved before they lived on the server: from localStorage, as `{name, face}`. */
export function legacyStyles(
  raw: string | null,
): { name: string; face: FaceData }[] {
  try {
    const list: unknown = JSON.parse(raw ?? "[]");
    if (!Array.isArray(list)) return [];
    return list.flatMap((p: { name?: unknown; face?: unknown }) => {
      const face = normalizeFace(p.face);
      return face && typeof p.name === "string" ? [{ name: p.name, face }] : [];
    });
  } catch {
    return [];
  }
}

let running: Promise<void> | null = null;

/**
 * One-time move of the old browser-only list to the server: upload each style,
 * then clear the key. Best effort; styles not uploaded yet stay for next time.
 */
export function importLegacy(): Promise<void> {
  running ??= moveLegacy().finally(() => {
    running = null;
  });
  return running;
}

async function moveLegacy(): Promise<void> {
  try {
    const old = legacyStyles(localStorage.getItem(LEGACY_KEY));
    for (const [i, s] of old.entries()) {
      try {
        await facePresetsApi.create(s.name, s.face);
      } catch (err) {
        localStorage.setItem(LEGACY_KEY, JSON.stringify(old.slice(i)));
        throw err;
      }
    }
    localStorage.removeItem(LEGACY_KEY);
  } catch {
    // blocked storage or the server said no: try again on the next open
  }
}
