import { describe, expect, it } from "vitest";
import { bannerVisible, createUpdateStore } from "./updateStore";

describe("update banner", () => {
  it("is hidden until a new version is offered", () => {
    const s = createUpdateStore();
    expect(bannerVisible(s.get())).toBe(false);
    s.offer();
    expect(bannerVisible(s.get())).toBe(true);
  });

  it("closing hides it, and another offer brings it back", () => {
    const s = createUpdateStore();
    s.offer();
    s.dismiss();
    expect(bannerVisible(s.get())).toBe(false);
    s.offer();
    expect(bannerVisible(s.get())).toBe(true);
  });

  it("tells listeners about each change", () => {
    const s = createUpdateStore();
    let n = 0;
    const off = s.subscribe(() => n++);
    s.offer();
    s.dismiss();
    off();
    s.offer();
    expect(n).toBe(2);
  });
});
