import { describe, expect, it } from "vitest";
import { splitSse } from "./postStream";

describe("splitSse", () => {
  it("returns whole events and keeps the unfinished tail", () => {
    const r = splitSse('data: {"a":1}\n\ndata: {"b":2}\n\ndata: {"c"');
    expect(r.data).toEqual(['{"a":1}', '{"b":2}']);
    expect(r.rest).toBe('data: {"c"');
  });

  it("ignores comments and keep-alives", () => {
    expect(splitSse(": ka\n\ndata: x\n\n").data).toEqual(["x"]);
  });
});
