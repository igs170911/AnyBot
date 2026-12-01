import { describe, expect, it } from "vitest";
import { canNext, hostOf } from "./setupState";

describe("canNext", () => {
  it("next_blocked_until_test_passes", () => {
    expect(canNext({ existing: false, way: null, passed: {} })).toBe(false);
    expect(canNext({ existing: false, way: "cloud", passed: {} })).toBe(false);
    expect(
      canNext({ existing: false, way: "cloud", passed: { cloud: false } }),
    ).toBe(false);
  });

  it("next_needs_the_open_row_to_pass", () => {
    const passed = { ollama: true };
    expect(canNext({ existing: false, way: "agent", passed })).toBe(false);
    expect(canNext({ existing: false, way: "ollama", passed })).toBe(true);
  });

  it("next_open_when_a_service_exists", () => {
    expect(canNext({ existing: true, way: null, passed: {} })).toBe(true);
  });
});

describe("hostOf", () => {
  it("shows_the_host_of_a_found_address", () => {
    expect(hostOf("http://10.0.0.30:11434/v1")).toBe("10.0.0.30");
    expect(hostOf("nonsense")).toBe("nonsense");
  });
});
