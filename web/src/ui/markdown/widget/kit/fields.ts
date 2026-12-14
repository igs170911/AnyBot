import type { KitWindow } from "./base";

/** Self-contained: serialized with the kit into the isolated document. */
export function kitFields(win: Window): void {
  const { define, h, words } = (win as KitWindow).abKit;
  let serial = 0;
  const label = (el: HTMLElement) =>
    el.getAttribute("label") || el.getAttribute("name") || "";
  const copy = (el: HTMLElement, input: HTMLElement, names: string) => {
    for (const key of names.split(" ")) {
      const v = el.getAttribute(key);
      if (v !== null) input.setAttribute(key, v);
    }
  };
  const bind = (
    el: HTMLElement,
    input: HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement,
  ) => {
    copy(
      el,
      input,
      "name required disabled readonly min max step minlength maxlength placeholder pattern rows",
    );
    if (!input.name) input.name = label(el);
    const sync = () =>
      el.setAttribute(
        "value",
        input.type === "checkbox"
          ? input.matches(":checked")
            ? "true"
            : "false"
          : input.value,
      );
    input.addEventListener("input", sync);
    input.addEventListener("change", sync);
    el.closest("form")?.addEventListener("reset", () => queueMicrotask(sync));
    sync();
  };
  const field = (el: HTMLElement, type: string) => {
    const value = el.getAttribute("value");
    const tag = ["select", "textarea"].includes(type) ? type : "input";
    const input = h(tag, tag === "input" ? { type } : {}) as
      | HTMLInputElement
      | HTMLSelectElement
      | HTMLTextAreaElement;
    if (input instanceof HTMLSelectElement) {
      for (const option of el.querySelectorAll("option,optgroup")) {
        if (option.parentElement === el) input.append(option);
      }
      if (value !== null)
        for (const opt of input.options)
          opt.defaultSelected = opt.value === value;
    } else if (input instanceof HTMLTextAreaElement)
      input.defaultValue = value ?? el.textContent ?? "";
    else if (type === "checkbox") {
      input.defaultChecked = el.hasAttribute("checked") || value === "true";
      input.setAttribute("role", "switch");
      input.setAttribute("data-switch", "");
    } else if (value !== null) input.defaultValue = value;
    const wrap = h("label", { class: "ab-field" }, [
      h("span", {}, [label(el)]),
      input,
    ]);
    if (
      type === "number" &&
      el.localName === "ab-stepper" &&
      input instanceof HTMLInputElement
    ) {
      const step = (dir: number) => {
        const btn = h(
          "button",
          { type: "button", "aria-label": dir > 0 ? words.more : words.less },
          [dir > 0 ? "+" : "−"],
        );
        btn.addEventListener("click", () => {
          if (input.disabled || input.readOnly || input.step === "any") return;
          const before = input.value;
          input.stepUp(dir);
          if (before === input.value) return;
          for (const name of ["input", "change"])
            input.dispatchEvent(new Event(name, { bubbles: true }));
        });
        return btn;
      };
      const id = `ab-step-${++serial}`;
      input.id = id;
      const caption = h("label", { for: id }, [label(el)]);
      el.classList.add("ab-field");
      el.replaceChildren(
        caption,
        h("div", { class: "ab-stepper" }, [step(-1), input, step(1)]),
      );
    } else el.replaceChildren(wrap);
    bind(el, input);
  };
  define("ab-input", (el) => field(el, "text"));
  define("ab-textarea", (el) => field(el, "textarea"));
  define("ab-number", (el) => field(el, "number"));
  define("ab-date", (el) => field(el, "date"));
  define("ab-time", (el) => field(el, "time"));
  define("ab-color", (el) => field(el, "color"));
  define("ab-select", (el) => field(el, "select"));
  define("ab-switch", (el) => field(el, "checkbox"));
  define("ab-stepper", (el) => field(el, "number"));

  const group = (el: HTMLElement, multi: boolean, stars = false) => {
    const id = `ab-options-${++serial}`;
    const name = el.getAttribute("name") || label(el) || id;
    const choices = h("div", { class: "ab-options" });
    const box = h("fieldset", { class: "ab-field" }, [
      h("legend", {}, [label(el)]),
      choices,
    ]);
    const values = el.getAttribute("value")?.split(",");
    const opts = stars
      ? Array.from({ length: 5 }, (_, i) =>
          h("option", { value: String(i + 1) }, ["★"]),
        )
      : [...el.querySelectorAll("option")];
    const inputs = opts.map((o, i) => {
      const text = o.textContent ?? "";
      const value = o.getAttribute("value") ?? text;
      const input = h("input", {
        type: multi ? "checkbox" : "radio",
        name,
        value,
      }) as HTMLInputElement;
      input.defaultChecked =
        values?.includes(value) ?? o.hasAttribute("selected");
      input.disabled =
        el.hasAttribute("disabled") || o.hasAttribute("disabled");
      if (stars) input.setAttribute("aria-label", String(i + 1));
      choices.append(h("label", {}, [input, h("span", {}, [text])]));
      return input;
    });
    const sync = () => {
      const selected = inputs.filter((i) => i.checked && !i.disabled);
      el.setAttribute("value", selected.map((i) => i.value).join(","));
      const first = inputs.find((i) => !i.disabled);
      if (first)
        first.required =
          el.hasAttribute("required") && (!multi || !selected.length);
      if (stars) {
        const rating = inputs.findIndex((item) => item.checked);
        inputs.forEach((input, i) => {
          input.parentElement?.toggleAttribute("data-lit", i <= rating);
        });
      }
    };
    el.replaceChildren(box);
    el.addEventListener("input", sync);
    el.closest("form")?.addEventListener("reset", () => queueMicrotask(sync));
    sync();
  };
  define("ab-radio", (el) => group(el, false));
  define("ab-multi", (el) => group(el, true));
  define("ab-rating", (el) => group(el, false, true));
}
