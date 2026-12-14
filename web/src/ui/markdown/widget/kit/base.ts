/**
 * The shared helpers of the widget kit, installed in the widget's own page as `window.abKit`.
 * Every kit function is copied into the sandboxed page as source text (`fn.toString()`), so it must not use
 * anything from outside its own body: no imports, no module-level values, no class fields.
 */

/** What the kit puts on the widget's window for the other parts. */
export type Words = Record<
  | "submit"
  | "reset"
  | "filter"
  | "invalid"
  | "all"
  | "prev"
  | "next"
  | "less"
  | "more"
  | "retry",
  string
>;
export type Kit = {
  words: Words;
  csv: (rows: string[][]) => void;
  /** An HTML element with attributes and children. */
  h: (
    tag: string,
    attrs?: Record<string, string>,
    kids?: (Node | string)[],
  ) => HTMLElement;
  /** An SVG element with attributes. */
  svg: (tag: string, attrs?: Record<string, string | number>) => SVGElement;
  /** The colour of series `i`, as a CSS value that follows the theme. */
  color: (i: number) => string;
  /** The JSON an element carries in its `data` attribute or as its text; `null` when it is not JSON. */
  data: (el: Element) => unknown;
  /** A number as people read it (thousands separated). */
  num: (n: number) => string;
  /** Register `<name>`: `render` runs once on each element when its children are there. */
  define: (name: string, render: (el: HTMLElement) => void) => void;
};

export type KitWindow = Window & { abKit: Kit };

export function kitBase(win: Window): void {
  const doc = win.document;
  const NS = "http://www.w3.org/2000/svg";
  const COLORS = ["--acc", "--blue", "--ok", "--amber", "--purple", "--bad"];
  const h: Kit["h"] = (tag, attrs, kids) => {
    const el = doc.createElement(tag);
    for (const [k, v] of Object.entries(attrs ?? {})) el.setAttribute(k, v);
    for (const k of kids ?? []) el.append(k);
    return el;
  };
  const svg: Kit["svg"] = (tag, attrs) => {
    const el = doc.createElementNS(NS, tag) as SVGElement;
    for (const [k, v] of Object.entries(attrs ?? {}))
      el.setAttribute(k, String(v));
    return el;
  };
  const data: Kit["data"] = (el) => {
    const raw = el.getAttribute("data") ?? el.textContent ?? "";
    try {
      return JSON.parse(raw.trim());
    } catch {
      return null;
    }
  };
  const ready = (fn: () => void) => {
    if (doc.readyState === "loading")
      doc.addEventListener("DOMContentLoaded", fn);
    else fn();
  };
  // defined once the page is parsed: an element upgraded while its start tag is read has no children yet
  const Base = (win as Window & typeof globalThis).HTMLElement;
  const define: Kit["define"] = (name, render) =>
    ready(() => {
      if (win.customElements.get(name)) return;
      win.customElements.define(
        name,
        class extends Base {
          connectedCallback() {
            if (this.hasAttribute("data-ab-done")) return;
            this.setAttribute("data-ab-done", "");
            render(this);
          }
        },
      );
    });
  (win as KitWindow).abKit = {
    csv: (rows) =>
      win.parent.postMessage({ type: "anybot-widget", kind: "csv", rows }, "*"),
    words: (win as Window & { abWords?: Words }).abWords ?? {
      submit: "Submit",
      reset: "Reset",
      filter: "Filter...",
      invalid: "Required",
      all: "All",
      prev: "Previous",
      next: "Next",
      less: "Decrease",
      more: "Increase",
      retry: "Not sent",
    },
    h,
    svg,
    color: (i) => `var(${COLORS[i % COLORS.length]})`,
    data,
    num: (n) => (Number.isFinite(n) ? n.toLocaleString() : ""),
    define,
  };
}
