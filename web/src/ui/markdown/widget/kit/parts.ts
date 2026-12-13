/**
 * The kit's layout and interactive parts: `<ab-card>`, `<ab-grid>`, `<ab-stat>`, `<ab-badge>`, `<ab-progress>`,
 * `<ab-steps>`, `<ab-tabs>`, `<ab-choice>`. Copied into the widget page as source text: self-contained.
 */
import type { KitWindow } from "./base";

export function kitParts(win: Window): void {
  const kit = (win as KitWindow).abKit;
  const { h, define } = kit;

  // a titled box; tone colours its edge
  define("ab-card", (el) => {
    const title = el.getAttribute("title");
    if (title) {
      el.removeAttribute("title");
      el.prepend(h("div", { class: "ab-card-title" }, [title]));
    }
  });

  // equal columns that wrap on a narrow screen
  define("ab-grid", (el) => {
    const cols = Number(el.getAttribute("cols") ?? "3");
    if (Number.isFinite(cols) && cols > 0)
      el.style.setProperty("--ab-cols", String(Math.min(cols, 6)));
  });

  // a number with its label and change; a change that starts with + is good, with - bad (or tone says)
  define("ab-stat", (el) => {
    const delta = el.getAttribute("delta") ?? "";
    const tone =
      el.getAttribute("tone") ??
      (delta.startsWith("-") ? "bad" : delta ? "ok" : "");
    const kids: (Node | string)[] = [
      h("div", { class: "ab-stat-label" }, [el.getAttribute("label") ?? ""]),
      h("div", { class: "ab-stat-value" }, [el.getAttribute("value") ?? ""]),
    ];
    if (delta)
      kids.push(
        h("div", { class: "ab-stat-delta", "data-tone": tone }, [delta]),
      );
    el.replaceChildren(...kids);
  });

  // a bar of value out of max, with its label and percent
  define("ab-progress", (el) => {
    const value = Number(el.getAttribute("value") ?? "0");
    const max = Number(el.getAttribute("max") ?? "100") || 100;
    const pct = Math.max(0, Math.min(100, (value / max) * 100));
    const label = el.getAttribute("label") ?? "";
    const bar = h("div", { class: "ab-progress-fill" });
    bar.style.width = `${pct}%`;
    el.setAttribute("role", "progressbar");
    el.setAttribute("aria-valuenow", String(Math.round(pct)));
    el.replaceChildren(
      h("div", { class: "ab-progress-head" }, [
        h("span", {}, [label]),
        h("span", {}, [`${Math.round(pct)}%`]),
      ]),
      h("div", { class: "ab-progress-track" }, [bar]),
    );
  });

  // tabs: each child <section title> is one tab
  define("ab-tabs", (el) => {
    const panes = [...el.children].filter((c) => c.tagName === "SECTION");
    const bar = h("div", { class: "ab-tabs-bar", role: "tablist" });
    const pick = (i: number) =>
      panes.forEach((p, j) => {
        (p as HTMLElement).hidden = i !== j;
        bar.children[j]?.setAttribute("aria-selected", String(i === j));
      });
    panes.forEach((p, i) => {
      const b = h("button", { type: "button", role: "tab" }, [
        p.getAttribute("title") ?? String(i + 1),
      ]);
      b.addEventListener("click", () => pick(i));
      bar.append(b);
    });
    el.prepend(bar);
    pick(0);
  });

  // a choice card: clicking it marks it and sends its words back as the person's message
  define("ab-choice", (el) => {
    const title = el.getAttribute("title");
    if (title) {
      el.removeAttribute("title");
      el.prepend(h("div", { class: "ab-card-title" }, [title]));
    }
    el.setAttribute("role", "button");
    el.setAttribute("tabindex", "0");
    const choose = () => {
      const say = el.getAttribute("send") ?? el.textContent?.trim() ?? "";
      for (const c of el.ownerDocument.querySelectorAll("ab-choice"))
        c.removeAttribute("data-picked");
      el.setAttribute("data-picked", "");
      const bridge = (
        win as unknown as { anybot?: { send: (s: string) => void } }
      ).anybot;
      if (say) bridge?.send(say);
    };
    el.addEventListener("click", choose);
    el.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        choose();
      }
    });
  });

  // badges and steps are styled only; registering them makes them known elements
  define("ab-badge", () => undefined);
  define("ab-steps", (el) => el.setAttribute("role", "list"));

  // collapsible section: click the header to expand or collapse details
  define("ab-collapse", (el) => {
    const title = el.getAttribute("title") ?? "";
    if (title) el.removeAttribute("title");
    const open = el.hasAttribute("open");
    const body = h("div", { class: "ab-collapse-body" });
    while (el.firstChild) body.append(el.firstChild);
    body.hidden = !open;
    const caret = h(
      "span",
      { class: "ab-collapse-caret", "aria-hidden": "true" },
      ["▸"],
    );
    const head = h(
      "button",
      {
        type: "button",
        class: "ab-collapse-head",
        "aria-expanded": String(open),
      },
      [caret, h("span", {}, [title])],
    );
    head.addEventListener("click", () => {
      const next = Boolean(body.hidden);
      body.hidden = !next;
      head.setAttribute("aria-expanded", String(next));
      el.toggleAttribute("open", next);
    });
    el.append(head, body);
  });

  // interactive tag filter: collects data-tag values from descendants and filters on click
  define("ab-filter", (el) => {
    const items = [...el.querySelectorAll<HTMLElement>("[data-tag]")];
    const tags: string[] = [];
    const splitTags = (s: string) =>
      s
        .split(/[\s,]+/)
        .map((x) => x.trim())
        .filter(Boolean);
    for (const item of items) {
      for (const tag of splitTags(item.getAttribute("data-tag") ?? "")) {
        if (!tags.includes(tag)) tags.push(tag);
      }
    }
    if (!tags.length) return;
    const allLabel = el.getAttribute("all") || "All";
    const bar = h("div", { class: "ab-filter-bar", role: "group" });
    const btns: HTMLElement[] = [];
    const pick = (chosen: string | null) => {
      for (const b of btns) {
        const active = (b.getAttribute("data-val") || null) === chosen;
        b.setAttribute("aria-pressed", String(active));
      }
      for (const item of items) {
        if (!chosen) {
          item.hidden = false;
        } else {
          const mine = splitTags(item.getAttribute("data-tag") ?? "");
          item.hidden = !mine.includes(chosen);
        }
      }
    };
    const mk = (label: string, val: string) => {
      const b = h(
        "button",
        {
          type: "button",
          class: "ab-filter-pill",
          "data-val": val,
          "aria-pressed": "false",
        },
        [label],
      );
      b.addEventListener("click", () => pick(val || null));
      btns.push(b);
      bar.append(b);
    };
    mk(allLabel, "");
    for (const tag of tags) mk(tag, tag);
    el.prepend(bar);
    pick(null);
  });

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
          placeholder: el.getAttribute("placeholder") || "Filter...",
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
    input.addEventListener("input", () => {
      show();
      el.dispatchEvent(new Event("input", { bubbles: true }));
    });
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
    const form = h("form", { class: "ab-form", novalidate: "" });
    while (el.firstChild) form.append(el.firstChild);
    const err = h("div", { class: "ab-form-err", role: "alert" });
    err.hidden = true;
    const submitBtn = h("button", { type: "submit", class: "primary" }, [
      el.getAttribute("submit") || "Submit",
    ]) as HTMLButtonElement;
    const resetBtn = h("button", { type: "reset" }, [
      el.getAttribute("reset") || "Reset",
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
      const missing: string[] = [];
      const data: Record<string, string> = {};
      for (const f of fields) {
        const val =
          f instanceof HTMLInputElement && f.type === "checkbox"
            ? f.checked
              ? "true"
              : ""
            : f.value.trim();
        if (f.hasAttribute("required") && !val) missing.push(f.name);
        else data[f.name] = val;
      }
      if (missing.length) {
        err.textContent = `Required: ${missing.join(", ")}`;
        err.hidden = false;
        return;
      }
      sent = true;
      submitBtn.disabled = true;
      const prefix = el.getAttribute("send") ?? "";
      const summary = Object.entries(data)
        .map(([k, v]) => `${k}=${v}`)
        .join(", ");
      const bridge = (
        win as unknown as { anybot?: { send: (s: string) => void } }
      ).anybot;
      bridge?.send(prefix ? `${prefix}: ${summary}` : summary);
    });
    el.append(form);
  });

  // line diff viewer: compares old and new text from JSON {"old","new"}
  define("ab-diff", (el) => {
    const raw = (kit.data(el) ?? {}) as { old?: unknown; new?: unknown };
    const a = String(raw.old ?? "").split("\n");
    const b = String(raw.new ?? "").split("\n");
    const out = h("div", { class: "ab-diff-box" });
    let i = 0;
    let j = 0;
    const row = (op: string, cls: string, line: string) =>
      h("div", { class: `ab-diff-line ${cls}` }, [
        h("span", { class: "ab-diff-op" }, [op]),
        h("span", {}, [line]),
      ]);
    while (i < a.length || j < b.length) {
      if (i < a.length && j < b.length && a[i] === b[j]) {
        out.append(row(" ", "ab-diff-eq", a[i] ?? ""));
        i++;
        j++;
      } else if (j < b.length && !a.slice(i).includes(b[j] ?? "")) {
        out.append(row("+", "ab-diff-add", b[j] ?? ""));
        j++;
      } else if (i < a.length) {
        out.append(row("-", "ab-diff-del", a[i] ?? ""));
        i++;
      } else {
        out.append(row("+", "ab-diff-add", b[j] ?? ""));
        j++;
      }
    }
    el.replaceChildren(out);
  });
}
