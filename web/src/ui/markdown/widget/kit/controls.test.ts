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

it("renders all typed controls and respects reset, bounds and required option groups", async () => {
  const send = vi.fn();
  vi.stubGlobal("anybot", { send });
  const box =
    mount(`<ab-form><ab-input name="title" required value="A"></ab-input><ab-textarea name="notes">hello</ab-textarea>
 <ab-date name="date" value="2026-12-01"></ab-date><ab-time name="time" value="15:30"></ab-time><ab-color name="tone" value="#abcdef"></ab-color>
 <ab-number name="min" min="0" value="3"></ab-number><ab-switch name="on"></ab-switch>
 <ab-select name="pick" value="2"><option value="1">One</option><option value="2">Two</option></ab-select>
 <ab-stepper name="qty" value="1" min="1" max="2"></ab-stepper>
 <ab-radio name="size"><option selected>S</option><option>M</option></ab-radio>
 <ab-multi name="extras" required><option>X</option><option>Y</option></ab-multi>
 <ab-rating name="stars" value="4"></ab-rating></ab-form>`);
  const form = box.querySelector("form");
  if (!form) throw new Error("no form");
  form.requestSubmit();
  expect(send).not.toHaveBeenCalled();
  box.querySelectorAll<HTMLInputElement>("ab-multi input")[1]?.click();
  const plus = box.querySelector<HTMLButtonElement>(
    "ab-stepper button:last-child",
  );
  plus?.click();
  plus?.click();
  form.requestSubmit();
  expect(send).toHaveBeenCalledWith(
    "title=A, notes=hello, date=2026-12-01, time=15:30, tone=#abcdef, min=3, on=false, pick=2, qty=2, size=S, extras=Y, stars=4",
  );
  form.reset();
  await Promise.resolve();
  expect(box.querySelector("ab-stepper")?.getAttribute("value")).toBe("1");
  expect(box.querySelector("ab-multi")?.getAttribute("value")).toBe("");
});

it("keeps carousel state, displays dated events and gives local quiz feedback", () => {
  const box =
    mount(`<ab-carousel><section><ab-input name="note"></ab-input></section><section>B</section></ab-carousel>
 <ab-timeline><li date="Mon">Start</li></ab-timeline><ab-sparkline>[1,1,1]</ab-sparkline>
 <ab-quiz label="Pick"><option>No</option><option correct feedback="Yes">OK</option></ab-quiz>`);
  const input = box.querySelector("input");
  if (!input) throw new Error("missing control");
  input.value = "saved";
  const next = box.querySelector<HTMLButtonElement>(
    ".ab-pages button:last-child",
  );
  next?.click();
  expect(box.querySelector("section")?.hidden).toBe(true);
  next?.click();
  expect(box.querySelector("input")?.value).toBe("saved");
  expect(box.querySelector("time")?.textContent).toBe("Mon");
  expect(box.querySelector("polyline")?.getAttribute("points")).not.toContain(
    "NaN",
  );
  box.querySelectorAll<HTMLButtonElement>("ab-quiz button")[1]?.click();
  expect(box.querySelector("ab-quiz output")?.textContent).toBe("✓ Yes");
});
