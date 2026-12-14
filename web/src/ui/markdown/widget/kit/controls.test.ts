import fc from "fast-check";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import { KIT_PARTS } from "./kit";

beforeAll(() => {
  for (const part of KIT_PARTS) part(window);
});
afterEach(() => {
  document.body.replaceChildren();
  vi.unstubAllGlobals();
});
function mount(html: string) {
  document.body.innerHTML = html;
  return document.body;
}
it("submits only checked options and retains repeated names", () => {
  const send = vi.fn();
  vi.stubGlobal("anybot", { send });
  fc.assert(
    fc.property(
      fc.integer({ min: 0, max: 4 }),
      fc.integer({ min: 1, max: 31 }),
      (picked, mask) => {
        const choices = Array.from({ length: 5 }, (_, i) => i);
        const box = mount(
          `<ab-form>${choices.map((i) => `<input type="radio" name="r" value="${i}" ${i === picked ? "checked" : ""}>`).join("")}${choices.map((i) => `<input type="checkbox" name="c" value="${i}" ${mask & (1 << i) ? "checked" : ""}>`).join("")}<input disabled name="ignore" value="secret"></ab-form>`,
        );
        box.querySelector("form")?.requestSubmit();
        expect(send).toHaveBeenLastCalledWith(
          `r=${picked}, c=${choices.filter((i) => mask & (1 << i)).join(" / ")}`,
        );
      },
    ),
  );
});
it("keeps a slider in sync with its form and emits one input per change", async () => {
  const box = mount(
    '<ab-form><ab-slider label="Rate" name="rate" value="5"></ab-slider></ab-form>',
  );
  const form = box.querySelector("form");
  const input = box.querySelector("input");
  if (!form || !input) throw new Error("missing slider");
  const changed = vi.fn();
  form.addEventListener("input", changed);
  input.value = "20";
  input.dispatchEvent(new Event("input", { bubbles: true }));
  expect(changed).toHaveBeenCalledTimes(1);
  expect(new FormData(form).get("rate")).toBe("20");
  form.reset();
  await Promise.resolve();
  expect(box.querySelector(".ab-slider-val")?.textContent).toBe("5");
});
it("supports arrow keys and one tab stop per tab list", () => {
  const box = mount(
    '<ab-tabs><section title="A">A</section><section title="B">B</section></ab-tabs>',
  );
  const [a, b] = box.querySelectorAll("button");
  a?.focus();
  a?.dispatchEvent(
    new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }),
  );
  expect(document.activeElement).toBe(b);
  expect(a?.tabIndex).toBe(-1);
  expect(b?.getAttribute("aria-selected")).toBe("true");
});
