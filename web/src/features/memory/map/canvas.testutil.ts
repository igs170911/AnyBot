import { vi } from "vitest";

/** jsdom has no canvas: counts what is drawn and keeps the words. */
export function fakeCanvas() {
  const calls: string[] = [];
  const texts: string[] = [];
  const g = new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "measureText")
          return (s: string) => ({ width: [...s].length * 12 });
        return (...a: unknown[]) => {
          calls.push(name);
          if (name === "fillText") texts.push(String(a[0]));
        };
      },
      set: () => true,
    },
  );
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(
    g as unknown as CanvasRenderingContext2D,
  );
  vi.stubGlobal("requestAnimationFrame", (f: () => void) => {
    f();
    return 1;
  });
  vi.stubGlobal("cancelAnimationFrame", () => {});
  return { calls, texts };
}

/** The window the canvas sits in; the map jumps instead of gliding. */
export function windowOf(w: number, h: number, phone = false) {
  vi.stubGlobal("matchMedia", (q: string) => ({
    matches: q.includes("reduced-motion") || (phone && q.includes("max-width")),
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(w);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(h);
}
