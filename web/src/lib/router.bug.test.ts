//! Property tests for the fixed route-reading bugs (#689).
import fc from "fast-check";
import { describe, it } from "vitest";
import { parseRoute } from "./router";

const segment = fc.oneof(
  fc.constantFrom(
    "chat",
    "memory",
    "bot",
    "map",
    "manage",
    "live",
    "automation",
    "0",
    "-3",
    "1.5",
    "7",
    "42",
    "x",
    "%",
    "%E4%BD",
    "",
  ),
  fc.string({ maxLength: 6 }),
  fc.nat(500).map(String),
);
const route = fc.constantFrom(
  "chat",
  "memory",
  "manage",
  "live",
  "automation",
  "",
);
const hash = fc
  .tuple(route, fc.array(segment, { maxLength: 5 }))
  .map(([first, parts]) => `#/${[first, ...parts].join("/")}`);

describe("parseRoute properties", () => {
  // bug: 245d6b75
  it("#/memory/bot/<id> opens that Bot's notes and never the Bot's chat", () => {
    fc.assert(
      fc.property(fc.nat(1000), (id) => {
        const r = parseRoute(`#/memory/bot/${id}`);
        return (
          r.page === "chat" &&
          r.view === "memory" &&
          r.bot === undefined &&
          r.memoryBot === (id > 0 ? id : undefined)
        );
      }),
    );
  });

  // bug: (new, found by this property) a malformed %-escape in #/live/ threw out of parseRoute
  it("any address is read without throwing, and every id in a route is a positive whole number", () => {
    fc.assert(
      fc.property(hash, (h) => {
        const r = parseRoute(h);
        if (r.page !== "chat") return true;
        const ids = [r.bot, r.thread, r.seq, r.note, r.memoryBot, r.flow];
        return ids.every(
          (n) => n === undefined || (Number.isInteger(n) && n > 0),
        );
      }),
    );
  });
});
