import { describe, expect, it } from "vitest";
import type { FaceData } from "../../../../avatar/face";
import { addPreset, loadPresets, removePreset } from "./presets";

const store = new Map<string, string>();
Object.defineProperty(globalThis, "localStorage", {
  configurable: true,
  value: {
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => void store.set(k, v),
  },
});

const face: FaceData = {
  shape: "gem",
  accessory: null,
  color: "#7fc8ff",
  worn: { back: { item: "wings" } },
};

describe("saved styles", () => {
  it("styles_are_saved_numbered_and_removed", () => {
    expect(loadPresets()).toEqual([]);
    addPreset(face);
    const list = addPreset({ ...face, shape: "cat" });
    expect(list.map((p) => p.name)).toEqual(["我的風格 1", "我的風格 2"]);
    expect(loadPresets()[0]?.face).toEqual(face);
    const first = list[0]?.id ?? "";
    expect(removePreset(first).map((p) => p.name)).toEqual(["我的風格 2"]);
  });

  it("broken_storage_gives_an_empty_list", () => {
    store.set("anybot.face.presets", "{not json");
    expect(loadPresets()).toEqual([]);
    store.set("anybot.face.presets", JSON.stringify([{ id: 1 }, { face: 3 }]));
    expect(loadPresets()).toEqual([]);
  });
});
