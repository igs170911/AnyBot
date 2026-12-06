import { afterEach, describe, expect, it } from "vitest";
import { ACCENTS, applyLook, LOOKS, lookValue } from "./looks";

afterEach(() => {
  for (const n of Object.keys(LOOKS))
    delete document.documentElement.dataset[n];
});

describe("looks", () => {
  // FR-set-10
  it("there_are_eight_accents_and_clay_is_the_default", () => {
    expect(ACCENTS).toHaveLength(8);
    expect(lookValue("accent", undefined)).toBe("clay");
    expect(lookValue("density", "nonsense")).toBe("loose");
    expect(lookValue("chat", null)).toBe("bot");
  });

  it("a_look_goes_on_the_page_as_a_data_attribute", () => {
    applyLook("accent", "moss");
    applyLook("density", "compact");
    applyLook("chat", "quiet");
    const d = document.documentElement.dataset;
    expect([d.accent, d.density, d.chat]).toEqual(["moss", "compact", "quiet"]);
  });

  it("an_unknown_value_paints_the_default_instead", () => {
    applyLook("accent", "purple");
    expect(document.documentElement.dataset.accent).toBe("clay");
  });
});
