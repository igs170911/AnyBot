//! Property tests for the fixed drawer-follows-the-Bot bug (#689): a pick holds for the turn, then the drawer follows the Bot again.
import { act, renderHook } from "@testing-library/react";
import fc from "fast-check";
import { afterEach, describe, it } from "vitest";
import {
  chooseLive,
  closeLive,
  followBot,
  openLive,
  pinLive,
  showLive,
  unpinLive,
  useLive,
} from "./liveStore";

afterEach(() => act(() => closeLive()));

const source = fc.constantFrom("browser", "screen:1", "screen:2");
const op = fc.oneof(
  fc.constant({ k: "open" as const }),
  source.map((s) => ({ k: "choose" as const, s })),
  source.map((s) => ({ k: "show" as const, s })),
  fc.constant({ k: "follow" as const }),
  source.map((s) => ({ k: "pin" as const, s })),
  fc.constant({ k: "unpin" as const }),
  fc.constant({ k: "close" as const }),
);

function run(o: { k: string; s?: string }) {
  const s = o.s ?? "browser";
  if (o.k === "open") openLive();
  else if (o.k === "choose") chooseLive(s);
  else if (o.k === "show") showLive(s);
  else if (o.k === "follow") followBot();
  else if (o.k === "pin") pinLive({ thread: 5, source: s });
  else if (o.k === "unpin") unpinLive();
  else closeLive();
}

describe("liveStore properties", () => {
  // bug: 5e572d43
  it("a closed drawer holds nothing, a pinned one has no pick, and the end of a turn always sets the drawer following the Bot", () => {
    fc.assert(
      fc.property(fc.array(op, { maxLength: 12 }), (ops) => {
        const { result, unmount } = renderHook(() => useLive());
        let ok = true;
        for (const o of ops) {
          act(() => run(o));
          const w = result.current;
          if (!w.open && (w.pick !== null || w.pin !== null)) ok = false;
          if (w.pin !== null && w.pick !== null) ok = false;
          if (o.k === "follow" && w.pick !== null) ok = false;
        }
        act(() => followBot());
        if (result.current.pick !== null) ok = false;
        act(() => closeLive());
        unmount();
        return ok;
      }),
    );
  });

  // bug: 5e572d43
  it("a picture the person picked holds, whatever the Bot shows meanwhile, until the turn ends", () => {
    fc.assert(
      fc.property(
        source,
        fc.array(fc.constantFrom("choose", "show", "noop"), { maxLength: 5 }),
        source,
        (first, middle, other) => {
          const { result, unmount } = renderHook(() => useLive());
          act(() => openLive());
          act(() => chooseLive(first));
          let want = first;
          for (const m of middle) {
            if (m === "choose") {
              act(() => chooseLive(other));
              want = other;
            } else if (m === "show") {
              act(() => showLive(other));
              want = other;
            }
            if (result.current.pick !== want) {
              unmount();
              return false;
            }
          }
          act(() => followBot());
          const after = result.current.pick;
          act(() => closeLive());
          unmount();
          return after === null;
        },
      ),
    );
  });
});
