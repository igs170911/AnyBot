import { describe, expect, it } from "vitest";
import type { Machine } from "../../../lib/machinesApi";
import { facts, seen, state, titleOf } from "./machines";

const base: Machine = {
  id: 2,
  ref: "2",
  name: "nas",
  alias: "",
  is_host: false,
  online: true,
  caps: {
    os: "linux",
    arch: "x86_64",
    screen: false,
    browser: true,
    sandbox: true,
    version: "0.1.0",
    protocol: 1,
  },
  version: "0.1.0",
  needs_update: false,
  last_seen_ms: null,
  fingerprint: "",
};

describe("machine rows", () => {
  it("shows the alias after the name", () => {
    expect(titleOf(base)).toBe("nas");
    expect(titleOf({ ...base, alias: "家裡那台" })).toBe("nas (家裡那台)");
  });

  it("lists what the machine can do and says what it lacks", () => {
    const f = facts(base);
    expect(f[0]).toBe("手腳");
    expect(f).toContain("linux x86_64");
    expect(f).toContain("沒有螢幕");
    expect(f).toContain("瀏覽器");
    expect(facts({ ...base, caps: null })).toEqual(["手腳"]);
    expect(facts({ ...base, is_host: true })[0]).toBe("主機");
  });

  it("is online, offline, or needs an update", () => {
    expect(state(base, "0.2.0")).toEqual({ status: "ok", label: "在線" });
    expect(state({ ...base, online: false }, "0.2.0").status).toBe("untested");
    const old = state({ ...base, needs_update: true }, "0.2.0");
    expect(old).toEqual({ status: "error", label: "要更新到 0.2.0" });
  });

  it("says when an offline machine was last heard of", () => {
    const now = 10 * 60_000;
    expect(seen(base, now)).toBeUndefined();
    expect(seen({ ...base, online: false }, now)).toBe("還沒連上過");
    expect(seen({ ...base, online: false, last_seen_ms: 0 }, now)).toBe(
      "最後在線 10 分鐘前",
    );
    expect(
      seen({ ...base, is_host: true, online: false }, now),
    ).toBeUndefined();
  });
});
