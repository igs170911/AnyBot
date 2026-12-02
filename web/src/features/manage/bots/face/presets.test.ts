import { beforeEach, describe, expect, it, vi } from "vitest";
import type { FaceData } from "../../../../avatar/face";

const made: { name: string; face: unknown }[] = [];
let failAt = -1;
vi.mock("../../../../lib/facePresetsApi", () => ({
  facePresetsApi: {
    create: async (name: string, face: unknown) => {
      if (made.length === failAt) throw new Error("no");
      made.push({ name, face });
      return { id: made.length, name, face };
    },
    list: async () => made.map((m, i) => ({ id: i + 1, ...m })),
    remove: async (id: number) => void made.splice(id - 1, 1),
  },
}));

const store = new Map<string, string>();
Object.defineProperty(globalThis, "localStorage", {
  configurable: true,
  value: {
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => void store.set(k, v),
    removeItem: (k: string) => void store.delete(k),
  },
});

const { addPreset, importLegacy, legacyStyles, loadPresets, removePreset } =
  await import("./presets");

const face: FaceData = {
  shape: "gem",
  accessory: null,
  color: "#7fc8ff",
  worn: { back: { item: "wings" } },
};

beforeEach(() => {
  made.length = 0;
  failAt = -1;
  store.clear();
});

describe("saved styles", () => {
  it("styles_are_saved_numbered_and_removed", async () => {
    expect(await loadPresets()).toEqual([]);
    await addPreset(face);
    const list = await addPreset({ ...face, shape: "cat" });
    expect(list.map((p) => p.name)).toEqual(["我的風格 1", "我的風格 2"]);
    expect((await loadPresets())[0]?.face).toEqual(face);
    const first = list[0]?.id ?? 0;
    expect((await removePreset(first)).map((p) => p.name)).toEqual([
      "我的風格 2",
    ]);
  });

  it("broken_storage_gives_no_legacy_styles", () => {
    expect(legacyStyles("{not json")).toEqual([]);
    expect(legacyStyles(JSON.stringify([{ id: 1 }, { face: 3 }]))).toEqual([]);
  });

  it("old_browser_styles_are_uploaded_once_and_the_key_cleared", async () => {
    store.set(
      "anybot.face.presets",
      JSON.stringify([{ id: "p1", name: "舊的", face }]),
    );
    expect((await loadPresets()).map((p) => p.name)).toEqual(["舊的"]);
    expect(store.has("anybot.face.presets")).toBe(false);
    await importLegacy();
    expect(made).toHaveLength(1);
  });

  it("a_failed_upload_keeps_the_rest_for_next_time", async () => {
    const old = [
      { name: "甲", face },
      { name: "乙", face },
    ];
    store.set("anybot.face.presets", JSON.stringify(old));
    failAt = 1;
    await importLegacy();
    expect(made.map((m) => m.name)).toEqual(["甲"]);
    expect(legacyStyles(store.get("anybot.face.presets") ?? null)).toHaveLength(
      1,
    );
    failAt = -1;
    await importLegacy();
    expect(made.map((m) => m.name)).toEqual(["甲", "乙"]);
    expect(store.has("anybot.face.presets")).toBe(false);
  });
});
