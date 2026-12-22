import { describe, expect, it } from "vitest";
import { canNext, hostOf } from "./setupState";

describe("canNext", () => {
  it("next_blocked_until_a_row_is_filled", () => {
    expect(canNext({ existing: false, way: null, ready: {} })).toBe(false);
    expect(canNext({ existing: false, way: "cloud", ready: {} })).toBe(false);
    expect(
      canNext({ existing: false, way: "cloud", ready: { cloud: false } }),
    ).toBe(false);
  });

  it("next_needs_the_chosen_row_to_be_ready", () => {
    const ready = { ollama: true };
    expect(canNext({ existing: false, way: "agent", ready })).toBe(false);
    expect(canNext({ existing: false, way: "ollama", ready })).toBe(true);
  });

  it("next_open_when_a_service_exists", () => {
    expect(canNext({ existing: true, way: null, ready: {} })).toBe(true);
  });
});

describe("hostOf", () => {
  it("shows_the_host_of_a_found_address", () => {
    expect(hostOf("http://10.0.0.30:11434/v1")).toBe("10.0.0.30");
    expect(hostOf("nonsense")).toBe("nonsense");
  });
});
