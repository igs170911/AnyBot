/**
 * `<ab-chart type="bar|line|pie|donut|radar">`: a small SVG chart from JSON
 * `{"labels":[...],"series":[{"name":"...","values":[...]}]}` (or `{"labels":[...],"values":[...]}`), in the theme's
 * colours, with the value of each point on hover. Copied into the widget page as source text: self-contained.
 */
import type { KitWindow } from "./base";

/** The chart's data once read: one name, one list of values, and its stable colour index. */
type Series = { name: string; values: number[]; idx: number };

export function kitChart(win: Window): void {
  const kit = (win as KitWindow).abKit;
  const { h, svg, color, num, define } = kit;
  // about as wide as the chat column, so its words are drawn near their real size
  const W = 720;
  const H = 240;
  const PAD = { l: 48, r: 12, t: 12, b: 28 };

  const read = (raw: unknown): { labels: string[]; series: Series[] } => {
    const d = (raw ?? {}) as {
      labels?: unknown[];
      values?: unknown[];
      series?: { name?: unknown; values?: unknown[] }[];
    };
    const nums = (v: unknown[] | undefined) =>
      (v ?? []).map((x) => Number(x) || 0);
    const series = Array.isArray(d.series)
      ? d.series.map((s, i) => ({
          name: String(s.name ?? i + 1),
          values: nums(s.values),
          idx: i,
        }))
      : [{ name: "", values: nums(d.values), idx: 0 }];
    return { labels: (d.labels ?? []).map(String), series };
  };

  // the top of the axis: 1, 2 or 5 times a power of ten, at least the largest value
  const top = (m: number) => {
    if (m <= 0) return 1;
    const p = 10 ** Math.floor(Math.log10(m));
    return ([1, 2, 5, 10].find((k) => k * p >= m) ?? 10) * p;
  };

  const text = (x: number, y: number, s: string, anchor = "middle") => {
    const t = svg("text", {
      x,
      y,
      "text-anchor": anchor,
      class: "ab-chart-text",
    });
    t.textContent = s;
    return t;
  };

  const tip = (el: SVGElement, s: string) => {
    const t = svg("title");
    t.textContent = s;
    el.append(t);
    return el;
  };

  const axes = (root: SVGElement, max: number, labels: string[]) => {
    for (let i = 0; i <= 4; i++) {
      const v = (max / 4) * i;
      const y = H - PAD.b - ((H - PAD.t - PAD.b) * i) / 4;
      root.append(
        svg("line", {
          x1: PAD.l,
          x2: W - PAD.r,
          y1: y,
          y2: y,
          class: "ab-chart-grid",
        }),
        text(PAD.l - 6, y + 4, num(v), "end"),
      );
    }
    const step = (W - PAD.l - PAD.r) / Math.max(labels.length, 1);
    labels.forEach((l, i) => {
      root.append(text(PAD.l + step * (i + 0.5), H - 8, l));
    });
    return step;
  };

  const bars = (root: SVGElement, labels: string[], series: Series[]) => {
    const max = top(Math.max(0, ...series.flatMap((s) => s.values)));
    const step = axes(root, max, labels);
    const inner = H - PAD.t - PAD.b;
    const w = (step * 0.7) / series.length;
    series.forEach((s, si) => {
      s.values.forEach((v, i) => {
        const bh = (inner * Math.max(v, 0)) / max;
        const x = PAD.l + step * i + step * 0.15 + w * si;
        const r = svg("rect", {
          x,
          y: H - PAD.b - bh,
          width: Math.max(w - 2, 1),
          height: bh,
        });
        r.setAttribute("style", `fill:${color(s.idx)}`);
        root.append(
          tip(r, `${s.name ? `${s.name} ` : ""}${labels[i] ?? ""}: ${num(v)}`),
        );
      });
    });
  };

  const lines = (root: SVGElement, labels: string[], series: Series[]) => {
    const max = top(Math.max(0, ...series.flatMap((s) => s.values)));
    const step = axes(root, max, labels);
    const inner = H - PAD.t - PAD.b;
    series.forEach((s) => {
      const pts = s.values.map((v, i) => [
        PAD.l + step * (i + 0.5),
        H - PAD.b - (inner * v) / max,
      ]);
      const path = svg("polyline", {
        points: pts.map((p) => p.join(",")).join(" "),
        class: "ab-chart-line",
      });
      path.setAttribute("style", `stroke:${color(s.idx)}`);
      root.append(path);
      pts.forEach(([x, y], i) => {
        const dot = svg("circle", { cx: x ?? 0, cy: y ?? 0, r: 4 });
        dot.setAttribute("style", `fill:${color(s.idx)}`);
        root.append(
          tip(
            dot,
            `${s.name ? `${s.name} ` : ""}${labels[i] ?? ""}: ${num(s.values[i] ?? 0)}`,
          ),
        );
      });
    });
  };

  const pie = (
    root: SVGElement,
    labels: string[],
    values: number[],
    hole: boolean,
  ) => {
    const total = values.reduce((a, b) => a + Math.max(b, 0), 0) || 1;
    const [cx, cy, r] = [H / 2, H / 2, H / 2 - 8];
    let angle = -Math.PI / 2;
    values.forEach((v, i) => {
      const part = Math.max(v, 0) / total;
      const end = angle + part * Math.PI * 2;
      const big = part > 0.5 ? 1 : 0;
      const at = (a: number) =>
        `${cx + r * Math.cos(a)} ${cy + r * Math.sin(a)}`;
      const d =
        part >= 0.9999
          ? `M ${cx - r} ${cy} a ${r} ${r} 0 1 0 ${2 * r} 0 a ${r} ${r} 0 1 0 ${-2 * r} 0`
          : `M ${cx} ${cy} L ${at(angle)} A ${r} ${r} 0 ${big} 1 ${at(end)} Z`;
      const slice = svg("path", { d });
      slice.setAttribute("style", `fill:${color(i)}`);
      const pct = Math.round(part * 100);
      root.append(tip(slice, `${labels[i] ?? ""}: ${num(v)} (${pct}%)`));
      root.append(
        text(
          W - 180,
          28 + i * 22,
          `${labels[i] ?? ""}  ${num(v)}  ${pct}%`,
          "start",
        ),
      );
      const key = svg("rect", {
        x: W - 200,
        y: 17 + i * 22,
        width: 12,
        height: 12,
        rx: 2,
      });
      key.setAttribute("style", `fill:${color(i)}`);
      root.append(key);
      angle = end;
    });
    if (hole)
      root.append(
        svg("circle", { cx, cy, r: r * 0.55, class: "ab-chart-hole" }),
      );
  };

  // each label is a direction, each series a shape: how something does on several sides at once
  const radar = (root: SVGElement, labels: string[], series: Series[]) => {
    const [cx, cy, r] = [170, 134, 100];
    const max = top(Math.max(0, ...series.flatMap((s) => s.values)));
    const at = (i: number, part: number) => {
      const a = (i / labels.length) * Math.PI * 2 - Math.PI / 2;
      return [
        cx + r * part * Math.cos(a),
        cy + r * part * Math.sin(a),
      ] as const;
    };
    const ring = (parts: number[]) =>
      parts.map((p, i) => at(i, p).join(",")).join(" ");
    for (const part of [0.25, 0.5, 0.75, 1])
      root.append(
        svg("polygon", {
          points: ring(labels.map(() => part)),
          class: "ab-chart-web",
        }),
      );
    labels.forEach((l, i) => {
      const [x, y] = at(i, 1);
      root.append(
        svg("line", { x1: cx, y1: cy, x2: x, y2: y, class: "ab-chart-web" }),
      );
      const [lx, ly] = at(i, 1.14);
      const side = Math.abs(lx - cx) < 8 ? "middle" : lx > cx ? "start" : "end";
      root.append(text(lx, ly + 4, l, side));
    });
    series.forEach((s) => {
      const parts = labels.map((_, i) => Math.max(0, s.values[i] ?? 0) / max);
      const shape = svg("polygon", { points: ring(parts) });
      shape.setAttribute(
        "style",
        `fill:${color(s.idx)};fill-opacity:.18;stroke:${color(s.idx)};stroke-width:2`,
      );
      root.append(shape);
      parts.forEach((p, i) => {
        const [x, y] = at(i, p);
        const dot = svg("circle", { cx: x, cy: y, r: 4 });
        dot.setAttribute("style", `fill:${color(s.idx)}`);
        root.append(
          tip(
            dot,
            `${s.name ? `${s.name} ` : ""}${labels[i] ?? ""}: ${num(s.values[i] ?? 0)}`,
          ),
        );
      });
    });
  };

  define("ab-chart", (el) => {
    const { labels, series } = read(kit.data(el));
    const type = el.getAttribute("type") ?? "bar";
    const title = el.getAttribute("title") ?? "";
    const root = svg("svg", { viewBox: `0 0 ${W} ${H}`, role: "img" });
    root.setAttribute("aria-label", title);
    if (type === "radar") {
      root.setAttribute("viewBox", "0 0 340 260");
      root.setAttribute("data-round", "");
    }
    const hidden = new Set<number>();
    const active = () => series.filter((s) => !hidden.has(s.idx));
    const draw = () => {
      root.replaceChildren();
      const vis = active();
      if (type === "pie" || type === "donut")
        pie(root, labels, series[0]?.values ?? [], type === "donut");
      else if (type === "radar") radar(root, labels, vis);
      else if (!vis.length) axes(root, 1, labels);
      else if (type === "line") lines(root, labels, vis);
      else bars(root, labels, vis);
    };
    draw();
    const kids: Node[] = [];
    const hasExport = el.hasAttribute("export");
    if (title || hasExport) {
      const head = h("div", { class: "ab-chart-head" });
      if (title) head.append(h("div", { class: "ab-card-title" }, [title]));
      if (hasExport) {
        const btn = h("button", { type: "button", class: "ab-chart-export" }, [
          "CSV",
        ]);
        btn.addEventListener("click", () => {
          const vis = active();
          kit.csv([
            ["Label", ...vis.map((s) => s.name || "Value")],
            ...labels.map((l, i) => [
              l,
              ...vis.map((s) => String(s.values[i] ?? "")),
            ]),
          ]);
        });
        head.append(btn);
      }
      kids.push(head);
    }
    kids.push(root);
    const named = series.filter((s) => s.name).length;
    if (named > 1 && type !== "pie" && type !== "donut") {
      // interactive legend: click a series to toggle it without calling the model
      const keys = series.map((s, i) => {
        const key = h("i");
        key.style.background = color(i);
        const btn = h(
          "button",
          {
            type: "button",
            class: "ab-chart-key",
            "aria-pressed": "true",
          },
          [h("span", {}, [key, s.name])],
        );
        btn.addEventListener("click", () => {
          if (hidden.has(s.idx)) hidden.delete(s.idx);
          else hidden.add(s.idx);
          btn.setAttribute("aria-pressed", String(!hidden.has(s.idx)));
          draw();
        });
        return btn;
      });
      kids.push(h("div", { class: "ab-chart-legend" }, keys));
    }
    el.replaceChildren(...kids);
  });
}
