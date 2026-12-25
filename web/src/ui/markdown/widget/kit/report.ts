/**
 * The kit's parts for an illustrated report: `<ab-hero>` (what it is about, large), `<ab-score>` (a ring),
 * `<ab-parts>` (a thing taken apart, piece by piece), `<ab-rank>` (bars from the largest), `<ab-pros>`, `<ab-cons>`.
 * Copied into the widget page as source text: self-contained.
 */
import type { KitWindow } from "./base";

export function kitReport(win: Window): void {
  const { h, svg, num, define } = (win as KitWindow).abKit;

  /** The list items of `el`; a model that forgets the `<li>` still gets its children shown. */
  const items = (el: HTMLElement) =>
    [...el.children].filter((c): c is HTMLElement => c.tagName === "LI");

  // the head of a report: a small line, the subject large, a line under it; what is inside stands at the right
  define("ab-hero", (el) => {
    const words = h("div", { class: "ab-hero-words" });
    for (const part of ["kicker", "title", "sub"]) {
      const said = el.getAttribute(part);
      if (said) words.append(h("div", { class: `ab-hero-${part}` }, [said]));
    }
    // a hover would say the title again
    el.removeAttribute("title");
    el.prepend(words);
  });

  // a score in a ring, coloured by how good it is (or by tone)
  define("ab-score", (el) => {
    const value = Number(el.getAttribute("value") ?? "0") || 0;
    const max = Number(el.getAttribute("max") ?? "100") || 100;
    const part = Math.max(0, Math.min(1, value / max));
    const label = el.getAttribute("label") ?? "";
    const tone =
      el.getAttribute("tone") ??
      (part >= 0.75 ? "ok" : part >= 0.5 ? "wait" : "bad");
    const round = 2 * Math.PI * 42;
    const root = svg("svg", { viewBox: "0 0 100 100", role: "img" });
    root.setAttribute("aria-label", `${label} ${num(value)}/${num(max)}`);
    const ring = (cls: string, share: number) =>
      svg("circle", {
        cx: 50,
        cy: 50,
        r: 42,
        class: cls,
        "stroke-dasharray": `${share * round} ${round}`,
        transform: "rotate(-90 50 50)",
      });
    const say = (y: number, cls: string, s: string) => {
      const text = svg("text", {
        x: 50,
        y,
        "text-anchor": "middle",
        class: cls,
      });
      text.textContent = s;
      return text;
    };
    root.append(
      ring("ab-score-ground", 1),
      ring("ab-score-ring", part),
      say(57, "ab-score-value", num(value)),
      say(73, "ab-score-max", `/ ${num(max)}`),
    );
    el.setAttribute("data-tone", tone);
    el.replaceChildren(
      root,
      ...(label ? [h("div", { class: "ab-score-label" }, [label])] : []),
    );
  });

  // a word, a plate, a formula taken apart: each <li key> is a large piece with what it means under it
  define("ab-parts", (el) => {
    el.setAttribute("role", "list");
    for (const li of items(el)) {
      const body = h("div", { class: "ab-parts-body" });
      while (li.firstChild) body.append(li.firstChild);
      li.append(
        h("div", { class: "ab-parts-key" }, [li.getAttribute("key") ?? ""]),
        body,
      );
    }
  });

  // bars from the largest to the smallest, each with its name and number
  define("ab-rank", (el) => {
    el.setAttribute("role", "list");
    const all = items(el).map((li) => ({
      li,
      v: Number((li.getAttribute("value") ?? "").replace(/[^\d.-]/g, "")) || 0,
    }));
    const most = Math.max(...all.map((x) => x.v), 0) || 1;
    all.sort((a, b) => b.v - a.v);
    all.forEach(({ li, v }, i) => {
      const words = h("div", { class: "ab-rank-words" });
      while (li.firstChild) words.append(li.firstChild);
      const fill = h("div", { class: "ab-progress-fill" });
      fill.style.width = `${Math.max(0, (v / most) * 100)}%`;
      li.append(
        h("span", { class: "ab-rank-no" }, [String(i + 1)]),
        words,
        h("span", { class: "ab-rank-value" }, [li.getAttribute("value") ?? ""]),
        h("div", { class: "ab-progress-track" }, [fill]),
      );
      el.append(li);
    });
  });

  // what speaks for it and against it: the marks are drawn by the styles
  define("ab-pros", (el) => el.setAttribute("role", "list"));
  define("ab-cons", (el) => el.setAttribute("role", "list"));
}
