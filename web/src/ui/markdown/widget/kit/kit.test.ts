import { JSDOM } from "jsdom";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { buildSrcdoc } from "../srcdoc";
import { KIT_PARTS } from "./kit";
import { kitSample } from "./sample";

beforeAll(() => {
  for (const part of KIT_PARTS) part(window);
});

afterEach(() => {
  document.body.replaceChildren();
});

function put(html: string): HTMLElement {
  const box = document.createElement("div");
  box.innerHTML = html;
  document.body.append(box);
  return box;
}

describe("widget kit", () => {
  it("a_stat_shows_its_label_value_and_a_coloured_change", () => {
    const box = put(
      '<ab-stat label="Fans" value="1,204" delta="-3%"></ab-stat>',
    );
    expect(box.querySelector(".ab-stat-label")?.textContent).toBe("Fans");
    expect(box.querySelector(".ab-stat-value")?.textContent).toBe("1,204");
    const delta = box.querySelector(".ab-stat-delta");
    expect(delta?.getAttribute("data-tone")).toBe("bad");
  });

  it("a_progress_bar_is_as_long_as_its_share_and_says_it", () => {
    const box = put(
      '<ab-progress value="30" max="120" label="Posts"></ab-progress>',
    );
    const fill = box.querySelector<HTMLElement>(".ab-progress-fill");
    expect(fill?.style.width).toBe("25%");
    expect(
      box.querySelector("ab-progress")?.getAttribute("aria-valuenow"),
    ).toBe("25");
  });

  it("tabs_show_one_section_at_a_time", () => {
    const box = put(
      '<ab-tabs><section title="A">one</section><section title="B">two</section></ab-tabs>',
    );
    const [a, b] = [...box.querySelectorAll("section")];
    expect([a?.hidden, b?.hidden]).toEqual([false, true]);
    box.querySelectorAll<HTMLButtonElement>(".ab-tabs-bar button")[1]?.click();
    expect([a?.hidden, b?.hidden]).toEqual([true, false]);
  });

  it("a_choice_is_marked_and_sends_its_words_as_the_person", () => {
    const send = vi.fn();
    (window as unknown as { anybot: unknown }).anybot = { send };
    const box = put(
      '<ab-choice title="One" send="use one">a</ab-choice><ab-choice send="use two">b</ab-choice>',
    );
    const [one, two] = [...box.querySelectorAll<HTMLElement>("ab-choice")];
    one?.click();
    two?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
    expect(send.mock.calls).toEqual([["use one"], ["use two"]]);
    expect(one?.hasAttribute("data-picked")).toBe(false);
    expect(two?.hasAttribute("data-picked")).toBe(true);
    expect(one?.querySelector(".ab-card-title")?.textContent).toBe("One");
  });

  it("a_bar_chart_draws_a_bar_per_value_with_its_number_on_hover", () => {
    const data = {
      labels: ["Mon", "Tue"],
      series: [
        { name: "A", values: [3, 7] },
        { name: "B", values: [1, 2] },
      ],
    };
    const box = put(
      `<ab-chart type="bar" title="Week">${JSON.stringify(data)}</ab-chart>`,
    );
    const bars = box.querySelectorAll("rect");
    expect(bars).toHaveLength(4);
    expect(bars[1]?.querySelector("title")?.textContent).toBe("A Tue: 7");
    expect(box.querySelectorAll(".ab-chart-legend span")).toHaveLength(2);
    expect(box.querySelector(".ab-card-title")?.textContent).toBe("Week");
  });

  it("line_and_pie_charts_draw_their_points_and_slices", () => {
    const box = put(
      `<ab-chart type="line">${JSON.stringify({ labels: ["a", "b", "c"], values: [1, 5, 2] })}</ab-chart>` +
        `<ab-chart type="donut" data='${JSON.stringify({ labels: ["x", "y"], values: [1, 3] })}'></ab-chart>`,
    );
    const [line, donut] = [...box.querySelectorAll("ab-chart")];
    expect(line?.querySelectorAll("circle")).toHaveLength(3);
    expect(donut?.querySelectorAll("path")).toHaveLength(2);
    expect(donut?.querySelector("path title")?.textContent).toBe("x: 1 (25%)");
    expect(donut?.querySelector(".ab-chart-hole")).not.toBeNull();
  });

  it("a_chart_with_broken_data_draws_an_empty_chart_instead_of_failing", () => {
    const box = put('<ab-chart type="bar">not json</ab-chart>');
    expect(box.querySelector("svg")).not.toBeNull();
    expect(box.querySelectorAll("rect")).toHaveLength(0);
  });

  it("the_design_sample_uses_every_part_and_escapes_its_words", () => {
    const w = (s: string) => `${s}<b>`;
    const box = put(
      kitSample({
        fans: w("f"),
        posts: "p",
        reach: "r",
        days: "a,b",
        goal: "g",
        steps: ["1", "2", "3"],
        pick: "k",
        v1: "x",
        v2: "y",
        v1Body: "xb",
        v2Body: "yb",
        use: "u",
        done: "d",
      }),
    );
    for (const tag of [
      "ab-grid",
      "ab-stat",
      "ab-card",
      "ab-progress",
      "ab-badge",
      "ab-chart",
      "ab-steps",
      "ab-choice",
    ])
      expect(box.querySelector(tag), tag).not.toBeNull();
    expect(box.querySelector("b")).toBeNull();
    expect(box.querySelector(".ab-stat-label")?.textContent).toBe("f<b>");
  });

  // each part is copied into the widget page as text: it must run there with nothing from this module
  it("the_kit_runs_from_its_source_text_inside_a_widget_page", async () => {
    const html =
      '<ab-stat label="L" value="9"></ab-stat><ab-chart>{"labels":["a"],"values":[2]}</ab-chart>';
    const dom = new JSDOM(buildSrcdoc(html, {}), {
      runScripts: "dangerously",
      // the bridge watches the page's height; jsdom has no ResizeObserver
      beforeParse: (win) => {
        win.ResizeObserver = class {
          observe() {}
          unobserve() {}
          disconnect() {}
        };
      },
    });
    // the parts are defined once the page is parsed
    await new Promise((r) => setTimeout(r, 20));
    const doc = dom.window.document;
    expect(doc.querySelector(".ab-stat-value")?.textContent).toBe("9");
    expect(doc.querySelectorAll("ab-chart rect")).toHaveLength(1);
    dom.window.close();
  });
});
