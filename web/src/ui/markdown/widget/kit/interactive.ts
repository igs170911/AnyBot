/**
 * The kit's interactive data and input controls: `<ab-table>`, `<ab-checklist>`, `<ab-slider>`,
 * and `<ab-form>`. Copied into the widget page as source text: self-contained.
 */
import type { KitWindow } from "./base";

export function kitInteractive(win: Window): void {
  const kit = (win as KitWindow).abKit;
  const { h, define } = kit;

  // interactive table wrapper: optional search box, clickable column sorting and CSV export
  define("ab-table", (el) => {
    const table = el.querySelector("table");
    if (!table) return;
    const tbody = table.tBodies[0] ?? table;
    const rows = () =>
      [...tbody.querySelectorAll("tr")].filter((r) => !r.querySelector("th"));
    const hasSearch = el.hasAttribute("search");
    const hasExport = el.hasAttribute("export");
    if (hasSearch || hasExport) {
      const tools = h("div", { class: "ab-table-tools" });
      if (hasSearch) {
        const input = h("input", {
          type: "search",
          class: "ab-table-search",
          placeholder: el.getAttribute("placeholder") || kit.words.filter,
        }) as HTMLInputElement;
        input.addEventListener("input", () => {
          const q = input.value.trim().toLowerCase();
          for (const r of rows()) {
            const text = (r.textContent ?? "").toLowerCase();
            r.hidden = q !== "" && !text.includes(q);
          }
        });
        tools.append(input);
      }
      if (hasExport) {
        const btn = h("button", { type: "button", class: "ab-table-export" }, [
          "CSV",
        ]);
        btn.addEventListener("click", () => {
          const esc = (s: string) => `"${s.replace(/"/g, '""')}"`;
          const head = [...table.querySelectorAll("thead th")].map((c) =>
            esc((c.textContent ?? "").trim()),
          );
          const body = rows()
            .filter((r) => !r.hidden)
            .map((r) =>
              [...r.cells]
                .map((c) => esc((c.textContent ?? "").trim()))
                .join(","),
            );
          const csv =
            "\uFEFF" +
            (head.length ? [head.join(","), ...body] : body).join("\n");
          const url = URL.createObjectURL(
            new Blob([csv], { type: "text/csv;charset=utf-8" }),
          );
          const a = h("a", {
            href: url,
            download: "table.csv",
          }) as HTMLAnchorElement;
          a.click();
          URL.revokeObjectURL(url);
        });
        tools.append(btn);
      }
      el.prepend(tools);
    }
    if (el.hasAttribute("sort")) {
      const ths = [...table.querySelectorAll("thead th")];
      const numVal = (s: string) => {
        const cleaned = s.replace(/[$,%\s,]/g, "");
        return cleaned !== "" && Number.isFinite(Number(cleaned))
          ? Number(cleaned)
          : null;
      };
      ths.forEach((th, col) => {
        th.setAttribute("data-sortable", "");
        th.setAttribute("tabindex", "0");
        const doSort = () => {
          const cur = th.getAttribute("data-sort");
          const dir = cur === "asc" ? "desc" : "asc";
          for (const other of ths) other.removeAttribute("data-sort");
          th.setAttribute("data-sort", dir);
          const list = rows();
          list.sort((a, b) => {
            const at = (a.cells[col]?.textContent ?? "").trim();
            const bt = (b.cells[col]?.textContent ?? "").trim();
            const an = numVal(at);
            const bn = numVal(bt);
            const cmp =
              an !== null && bn !== null ? an - bn : at.localeCompare(bt);
            return dir === "asc" ? cmp : -cmp;
          });
          for (const r of list) tbody.append(r);
        };
        th.addEventListener("click", doSort);
        th.addEventListener("keydown", (e) => {
          if (
            (e as KeyboardEvent).key === "Enter" ||
            (e as KeyboardEvent).key === " "
          ) {
            e.preventDefault();
            doSort();
          }
        });
      });
    }
  });

  // interactive checklist: click items to toggle done state with live counter (0 token)
  define("ab-checklist", (el) => {
    const items = [...el.querySelectorAll("li")];
    if (!items.length) return;
    const count = h("div", { class: "ab-check-count" });
    const list = h("ul", { class: "ab-check-list" });
    const update = () => {
      const done = list.querySelectorAll("input:checked").length;
      count.textContent = `${done} / ${items.length}`;
    };
    for (const li of items) {
      const checked = li.hasAttribute("done");
      const box = h("input", { type: "checkbox" }) as HTMLInputElement;
      box.checked = checked;
      const text = h("span", { class: "ab-check-text" }, [
        li.textContent ?? "",
      ]);
      const row = h("label", { class: "ab-check-row" }, [box, text]);
      if (checked) row.setAttribute("data-done", "");
      box.addEventListener("change", () => {
        row.toggleAttribute("data-done", box.checked);
        update();
      });
      list.append(h("li", {}, [row]));
    }
    el.replaceChildren(count, list);
    update();
  });

  // interactive slider: shows live formatted value and dispatches input events for zero-token calculators
  define("ab-slider", (el) => {
    const label = el.getAttribute("label") ?? "";
    const min = el.getAttribute("min") ?? "0";
    const max = el.getAttribute("max") ?? "100";
    const step = el.getAttribute("step") ?? "1";
    const init = el.getAttribute("value") ?? min;
    const unit = el.getAttribute("unit") ?? "";
    const valEl = h("span", { class: "ab-slider-val" });
    const input = h("input", {
      type: "range",
      class: "ab-slider-range",
      min,
      max,
      step,
      value: init,
    }) as HTMLInputElement;
    const show = () => {
      const n = Number(input.value);
      valEl.textContent = `${Number.isFinite(n) ? n.toLocaleString() : input.value}${unit}`;
      el.setAttribute("value", input.value);
    };
    input.name = el.getAttribute("name") ?? "";
    if (label) input.setAttribute("aria-label", label);
    input.addEventListener("input", (event) => {
      show();
      if (!event.bubbles)
        el.dispatchEvent(new Event("input", { bubbles: true }));
    });
    el.closest("ab-form, form")?.addEventListener(
      "reset",
      () => queueMicrotask(show),
      true,
    );
    el.replaceChildren(
      h("div", { class: "ab-slider-head" }, [
        h("span", { class: "ab-slider-label" }, [label]),
        valEl,
      ]),
      input,
    );
    show();
  });

  // interactive form: validates required fields, supports reset, prevents duplicate submits, sends via anybot.send
  define("ab-form", (el) => {
    const form = h("form", {
      class: "ab-form",
      novalidate: "",
    }) as HTMLFormElement;
    while (el.firstChild) form.append(el.firstChild);
    const err = h("div", { class: "ab-form-err", role: "alert" });
    err.hidden = true;
    const submitBtn = h("button", { type: "submit", class: "primary" }, [
      el.getAttribute("submit") || kit.words.submit,
    ]) as HTMLButtonElement;
    const resetBtn = h("button", { type: "reset" }, [
      el.getAttribute("reset") || kit.words.reset,
    ]);
    const actions = h("div", { class: "ab-form-actions" }, [
      submitBtn,
      resetBtn,
    ]);
    form.append(err, actions);
    let sent = false;
    form.addEventListener("input", () => {
      sent = false;
      submitBtn.disabled = false;
      err.hidden = true;
    });
    form.addEventListener("reset", () => {
      sent = false;
      submitBtn.disabled = false;
      err.hidden = true;
    });
    form.addEventListener("submit", (e) => {
      e.preventDefault();
      if (sent) return;
      const fields = [
        ...form.querySelectorAll<
          HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement
        >("input[name],select[name],textarea[name]"),
      ];
      const missing = new Set<string>();
      const data = new Map<string, string[]>();
      for (const f of fields) {
        if (f.matches(":disabled") || !f.name) continue;
        if (!f.validity.valid || (f.required && !f.value.trim()))
          missing.add(f.name);
        if (f instanceof HTMLInputElement) {
          if (
            ["file", "password", "button", "submit", "reset", "image"].includes(
              f.type,
            )
          )
            continue;
          if ((f.type === "radio" || f.type === "checkbox") && !f.checked)
            continue;
        }
        const values = data.get(f.name) ?? [];
        if (f instanceof HTMLSelectElement) {
          for (const opt of f.selectedOptions)
            if (!opt.matches(":disabled")) values.push(opt.value.trim());
        } else if (f.type === "checkbox" && !f.hasAttribute("value"))
          values.push("true");
        else values.push(f.value.trim());
        data.set(f.name, values);
      }
      if (missing.size) {
        err.textContent = `${kit.words.invalid}: ${[...missing].join(", ")}`;
        err.hidden = false;
        return;
      }
      sent = true;
      submitBtn.disabled = true;
      const prefix = el.getAttribute("send") ?? "";
      const summary = [...data]
        .map(([k, v]) => `${k}=${v.join(" / ")}`)
        .join(", ");
      const bridge = (
        win as unknown as { anybot?: { send: (s: string) => void } }
      ).anybot;
      bridge?.send(prefix ? `${prefix}: ${summary}` : summary);
    });
    el.append(form);
  });
}
