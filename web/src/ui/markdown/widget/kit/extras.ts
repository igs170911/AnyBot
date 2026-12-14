import type { KitWindow } from "./base";

export function kitExtras(win: Window): void {
  const { define, h, svg, data, words } = (win as KitWindow).abKit;
  define("ab-carousel", (el) => {
    const pages = [...el.children].filter(
      (child): child is HTMLElement => child instanceof HTMLElement,
    );
    if (!pages.length) return;
    let at = 0;
    const status = h("output", { "aria-live": "polite" });
    const show = (next: number) => {
      at = (next + pages.length) % pages.length;
      pages.forEach((p, i) => {
        p.hidden = i !== at;
      });
      status.textContent = `${at + 1} / ${pages.length}`;
    };
    const button = (dir: number) => {
      const btn = h(
        "button",
        { type: "button", "aria-label": dir > 0 ? words.next : words.prev },
        [dir > 0 ? "→" : "←"],
      );
      btn.addEventListener("click", () => show(at + dir));
      return btn;
    };
    if (pages.length > 1) {
      const nav = h("div", { class: "ab-pages" }, [
        button(-1),
        status,
        button(1),
      ]);
      nav.addEventListener("keydown", (e) => {
        if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
          e.preventDefault();
          show(at + (e.key === "ArrowRight" ? 1 : -1));
        }
      });
      el.append(nav);
    }
    show(0);
  });
  define("ab-timeline", (el) => {
    el.setAttribute("role", "list");
    for (const li of el.querySelectorAll(":scope > li")) {
      const date = li.getAttribute("date");
      if (date) li.prepend(h("time", {}, [date]));
    }
  });
  define("ab-sparkline", (el) => {
    const values = data(el);
    if (
      !Array.isArray(values) ||
      values.length < 2 ||
      values.length > 5000 ||
      !values.every(Number.isFinite)
    )
      return;
    const low = Math.min(...values);
    const high = Math.max(...values);
    const root = svg("svg", {
      viewBox: "0 0 240 48",
      role: "img",
      "aria-label": el.getAttribute("label") || values.join(", "),
    });
    const points = values.map(
      (n, i) =>
        `${2 + (236 * i) / (values.length - 1)},${high === low ? 24 : 44 - (40 * (n - low)) / (high - low)}`,
    );
    root.append(
      svg("polyline", {
        points: points.join(" "),
        fill: "none",
        stroke: "var(--acc)",
        "stroke-width": 2,
        "stroke-linejoin": "round",
      }),
    );
    el.replaceChildren(root);
  });
  define("ab-quiz", (el) => {
    const result = h("output", { "aria-live": "polite" });
    const options = [...el.querySelectorAll("option")];
    const buttons = options.map((o) => {
      const b = h("button", { type: "button", "aria-pressed": "false" }, [
        o.textContent ?? "",
      ]);
      b.addEventListener("click", () => {
        for (const btn of buttons)
          btn.setAttribute("aria-pressed", String(btn === b));
        result.textContent = [
          o.hasAttribute("correct") ? "✓" : "✗",
          o.getAttribute("feedback") ?? "",
        ].join(" ");
        result.setAttribute("data-ok", String(o.hasAttribute("correct")));
      });
      return b;
    });
    el.replaceChildren(
      h("strong", {}, [el.getAttribute("label") ?? ""]),
      ...buttons,
      result,
    );
  });
}
