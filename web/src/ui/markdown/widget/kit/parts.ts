/**
 * The kit's layout and display parts: `<ab-card>`, `<ab-grid>`, `<ab-stat>`, `<ab-badge>`, `<ab-progress>`,
 * `<ab-steps>`, `<ab-tabs>`, `<ab-choice>`, `<ab-collapse>`, `<ab-filter>`, `<ab-diff>`.
 * Copied into the widget page as source text: self-contained.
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
        p.setAttribute("role", "tabpanel");
        bar.children[j]?.setAttribute("tabindex", i === j ? "0" : "-1");
        bar.children[j]?.setAttribute("aria-selected", String(i === j));
      });
    panes.forEach((p, i) => {
      const b = h("button", { type: "button", role: "tab" }, [
        p.getAttribute("title") ?? String(i + 1),
      ]);
      b.addEventListener("click", () => pick(i));
      b.addEventListener("keydown", (e) => {
        const n = panes.length;
        const next = new Map([
          ["ArrowRight", (i + 1) % n],
          ["ArrowLeft", (i + n - 1) % n],
          ["Home", 0],
          ["End", n - 1],
        ]).get(e.key);
        if (next === undefined) return;
        e.preventDefault();
        pick(next);
        (bar.children[next] as HTMLElement)?.focus();
      });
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
      for (const c of el.parentElement?.querySelectorAll(
        ":scope > ab-choice",
      ) ?? [])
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
    const allLabel = el.getAttribute("all") || kit.words.all;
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
