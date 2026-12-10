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
}
