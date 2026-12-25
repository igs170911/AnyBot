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
      "ab-hero",
      "ab-score",
      "ab-parts",
      "ab-rank",
      "ab-pros",
      "ab-cons",
    ])
      expect(box.querySelector(tag), tag).not.toBeNull();
    // only the sample's own bold word, none from what was given
    expect(box.querySelectorAll("b")).toHaveLength(1);
    expect(box.querySelector(".ab-stat-label")?.textContent).toBe("f<b>");
  });

  it("a_collapse_toggles_its_body_on_click", () => {
    const box = put('<ab-collapse title="Details"><p>hidden</p></ab-collapse>');
    const head = box.querySelector<HTMLButtonElement>(".ab-collapse-head");
    const body = box.querySelector<HTMLElement>(".ab-collapse-body");
    expect(head?.getAttribute("aria-expanded")).toBe("false");
    expect(body?.hidden).toBe(true);
    head?.click();
    expect(head?.getAttribute("aria-expanded")).toBe("true");
    expect(body?.hidden).toBe(false);
    head?.click();
    expect(body?.hidden).toBe(true);
  });

  it("a_filter_collects_tags_and_filters_matching_items", () => {
    const box = put(
      '<ab-filter all="All"><div data-tag="fast,free">A</div><div data-tag="paid">B</div></ab-filter>',
    );
    const pills = [
      ...box.querySelectorAll<HTMLButtonElement>(".ab-filter-pill"),
    ];
    const items = [...box.querySelectorAll<HTMLElement>("[data-tag]")];
    expect(pills.map((b) => b.textContent)).toEqual([
      "All",
      "fast",
      "free",
      "paid",
    ]);
    pills[3]?.click();
    expect(items.map((x) => x.hidden)).toEqual([true, false]);
    pills[0]?.click();
    expect(items.map((x) => x.hidden)).toEqual([false, false]);
  });

  it("a_table_filters_rows_and_sorts_numbers_and_text", () => {
    const box = put(
      "<ab-table search sort><table><thead><tr><th>Name</th><th>Score</th></tr></thead>" +
        "<tbody><tr><td>Beta</td><td>100</td></tr><tr><td>Alpha</td><td>20</td></tr><tr><td>Gamma</td><td>5</td></tr></tbody></table></ab-table>",
    );
    const ths = [...box.querySelectorAll<HTMLElement>("thead th")];
    ths[1]?.click();
    const order = () =>
      [...box.querySelectorAll("tbody tr")].map(
        (r) => r.querySelector("td")?.textContent,
      );
    expect(order()).toEqual(["Gamma", "Alpha", "Beta"]);
    ths[1]?.click();
    expect(order()).toEqual(["Beta", "Alpha", "Gamma"]);

    const input = box.querySelector<HTMLInputElement>(".ab-table-search");
    expect(input).not.toBeNull();
    if (input) {
      input.value = "alp";
      input.dispatchEvent(new Event("input"));
    }
    const vis = [...box.querySelectorAll<HTMLElement>("tbody tr")].map(
      (r) => !r.hidden,
    );
    expect(vis).toEqual([false, true, false]);
  });

  it("a_table_with_export_renders_a_csv_button", () => {
    const box = put(
      "<ab-table export><table><thead><tr><th>A</th></tr></thead><tbody><tr><td>1</td></tr></tbody></table></ab-table>",
    );
    expect(box.querySelector(".ab-table-export")?.textContent).toBe("CSV");
  });

  it("a_checklist_toggles_items_and_updates_the_live_counter", () => {
    const box = put(
      "<ab-checklist><li done>First</li><li>Second</li></ab-checklist>",
    );
    const count = box.querySelector(".ab-check-count");
    const checks = [...box.querySelectorAll<HTMLInputElement>("input")];
    expect(count?.textContent).toBe("1 / 2");
    checks[1]?.click();
    expect(count?.textContent).toBe("2 / 2");
    expect(checks[1]?.closest(".ab-check-row")?.hasAttribute("data-done")).toBe(
      true,
    );
  });

  it("a_slider_shows_its_formatted_value_and_dispatches_input", () => {
    const box = put(
      '<ab-slider label="Rate" min="0" max="20" value="7" unit="%"></ab-slider>',
    );
    const slider = box.querySelector("ab-slider");
    const range = box.querySelector<HTMLInputElement>("input[type=range]");
    const val = box.querySelector(".ab-slider-val");
    const onInput = vi.fn();
    slider?.addEventListener("input", onInput);
    expect(val?.textContent).toBe("7%");
    if (range) {
      range.value = "12";
      range.dispatchEvent(new Event("input"));
    }
    expect(val?.textContent).toBe("12%");
    expect(slider?.getAttribute("value")).toBe("12");
    expect(onInput).toHaveBeenCalledTimes(1);
  });

  it("a_chart_legend_toggles_series_without_calling_the_model_and_exports_csv", () => {
    const data = {
      labels: ["Mon", "Tue"],
      series: [
        { name: "A", values: [3, 7] },
        { name: "B", values: [1, 2] },
      ],
    };
    const box = put(
      `<ab-chart type="bar" title="Week" export>${JSON.stringify(data)}</ab-chart>`,
    );
    expect(box.querySelector(".ab-chart-export")?.textContent).toBe("CSV");
    expect(box.querySelectorAll("rect")).toHaveLength(4);
    const keys = [...box.querySelectorAll<HTMLButtonElement>(".ab-chart-key")];
    keys[0]?.click();
    expect(keys[0]?.getAttribute("aria-pressed")).toBe("false");
    expect(box.querySelectorAll("rect")).toHaveLength(2);
    keys[0]?.click();
    expect(box.querySelectorAll("rect")).toHaveLength(4);
  });

  it("a_form_validates_required_fields_and_prevents_duplicate_submit", () => {
    const send = vi.fn();
    (window as unknown as { anybot: unknown }).anybot = { send };
    const box = put(
      '<ab-form send="Apply"><input name="env" required /><input name="dry" type="checkbox" checked /><input name="note" value="ok" /></ab-form>',
    );
    const form = box.querySelector("form");
    const env = box.querySelector<HTMLInputElement>('input[name="env"]');
    const err = box.querySelector<HTMLElement>(".ab-form-err");
    form?.dispatchEvent(new Event("submit", { cancelable: true }));
    expect(send).not.toHaveBeenCalled();
    expect(err?.hidden).toBe(false);
    expect(err?.textContent).toContain("env");

    if (env) {
      env.value = "prod";
      env.dispatchEvent(new Event("input", { bubbles: true }));
    }
    form?.dispatchEvent(new Event("submit", { cancelable: true }));
    form?.dispatchEvent(new Event("submit", { cancelable: true }));
    expect(send).toHaveBeenCalledTimes(1);
    expect(send).toHaveBeenCalledWith("Apply: env=prod, dry=true, note=ok");

    form?.dispatchEvent(new Event("reset"));
    form?.dispatchEvent(new Event("submit", { cancelable: true }));
    expect(send).toHaveBeenCalledTimes(2);
  });

  it("a_table_exports_csv_and_sorts_by_keyboard", () => {
    const post = vi
      .spyOn(window, "postMessage")
      .mockImplementation(() => undefined);
    const box = put(
      "<ab-table sort export><table><thead><tr><th>Name</th><th>Score</th></tr></thead>" +
        "<tbody><tr><td>B</td><td>10</td></tr><tr><td>A</td><td>2</td></tr></tbody></table></ab-table>",
    );
    const ths = box.querySelectorAll<HTMLElement>("thead th");
    ths[1]?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    );
    expect(box.querySelector("tbody tr td")?.textContent).toBe("A");
    ths[0]?.dispatchEvent(
      new KeyboardEvent("keydown", { key: " ", bubbles: true }),
    );
    expect(ths[0]?.getAttribute("data-sort")).toBe("asc");

    box.querySelector<HTMLButtonElement>(".ab-table-export")?.click();
    expect(post).toHaveBeenCalledWith(
      {
        type: "anybot-widget",
        kind: "csv",
        rows: [
          ["Name", "Score"],
          ["A", "2"],
          ["B", "10"],
        ],
      },
      "*",
    );
    vi.restoreAllMocks();
  });

  it("a_diff_marks_removed_and_added_lines", () => {
    const box = put(
      `<ab-diff>${JSON.stringify({ old: "a\nb", new: "a\nc" })}</ab-diff>`,
    );
    expect(box.querySelectorAll(".ab-diff-eq")).toHaveLength(1);
    expect(box.querySelectorAll(".ab-diff-del")).toHaveLength(1);
    expect(box.querySelectorAll(".ab-diff-add")).toHaveLength(1);
  });

  // each part is copied into the widget page as text: it must run there with nothing from this module
  it("the_kit_runs_from_its_source_text_inside_a_widget_page", async () => {
    const html =
      '<ab-stat label="L" value="9"></ab-stat><ab-chart>{"labels":["a"],"values":[2]}</ab-chart>' +
      '<ab-collapse title="More" open><p>ok</p></ab-collapse>';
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
    expect(doc.querySelector(".ab-collapse-body")?.hasAttribute("hidden")).toBe(
      false,
    );
    dom.window.close();
  });
});
