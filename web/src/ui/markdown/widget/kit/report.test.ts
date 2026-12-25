import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { KIT_PARTS } from "./kit";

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

/** The parts of an illustrated report (FR-chat-27). */
describe("the report parts of the widget kit", () => {
  it("a_hero_says_its_words_once_and_keeps_what_is_inside_beside_them", () => {
    const box = put(
      '<ab-hero kicker="k" title="ABC-8888" sub="s"><ab-score value="8" max="10"></ab-score></ab-hero>',
    );
    const hero = box.querySelector("ab-hero");
    expect(hero?.firstElementChild?.textContent).toBe("kABC-8888s");
    expect(hero?.hasAttribute("title")).toBe(false);
    expect(hero?.lastElementChild?.tagName).toBe("AB-SCORE");
  });

  it("a_score_fills_its_ring_by_its_share_and_is_coloured_by_it", () => {
    const box = put(
      '<ab-score value="82" label="運勢"></ab-score><ab-score value="3" max="5"></ab-score><ab-score value="999" max="10"></ab-score><ab-score value="x"></ab-score>',
    );
    const all = [...box.querySelectorAll("ab-score")];
    expect(all.map((s) => s.getAttribute("data-tone"))).toEqual([
      "ok",
      "wait",
      "ok",
      "bad",
    ]);
    const filled = all.map((s) => {
      const [on, round] = (
        s.querySelector(".ab-score-ring")?.getAttribute("stroke-dasharray") ??
        ""
      )
        .split(" ")
        .map(Number);
      return Math.round(((on ?? 0) / (round ?? 1)) * 100);
    });
    expect(filled).toEqual([82, 60, 100, 0]);
    expect(all[0]?.querySelector("svg")?.getAttribute("aria-label")).toBe(
      "運勢 82/100",
    );
  });

  it("a_thing_taken_apart_shows_each_piece_over_what_it_means", () => {
    const box = put(
      '<ab-parts><li key="8"><b>發</b>財運</li><li>nothing</li></ab-parts>',
    );
    const [one, two] = [...box.querySelectorAll("li")];
    expect(one?.querySelector(".ab-parts-key")?.textContent).toBe("8");
    expect(one?.querySelector(".ab-parts-body")?.textContent).toBe("發財運");
    expect(two?.querySelector(".ab-parts-key")?.textContent).toBe("");
  });

  it("a_ranking_goes_from_the_largest_and_its_bars_are_as_long_as_their_share", () => {
    const box = put(
      '<ab-rank><li value="50%">b</li><li value="1,000">a</li><li value="250 元">c</li></ab-rank>',
    );
    const rows = [...box.querySelectorAll("li")];
    expect(
      rows.map((r) => r.querySelector(".ab-rank-words")?.textContent),
    ).toEqual(["a", "c", "b"]);
    expect(
      rows.map((r) => r.querySelector(".ab-rank-no")?.textContent),
    ).toEqual(["1", "2", "3"]);
    expect(
      rows.map(
        (r) => r.querySelector<HTMLElement>(".ab-progress-fill")?.style.width,
      ),
    ).toEqual(["100%", "25%", "5%"]);
    expect(rows[1]?.querySelector(".ab-rank-value")?.textContent).toBe(
      "250 元",
    );
  });

  it("a_radar_chart_has_a_side_for_each_label_and_a_shape_for_each_series", () => {
    const data = JSON.stringify({
      labels: ["a", "b", "c", "d", "e"],
      series: [
        { name: "x", values: [1, 2, 3, 4, 5] },
        { name: "y", values: [5, 4] },
      ],
    });
    const box = put(`<ab-chart type="radar">${data}</ab-chart>`);
    const shapes = box.querySelectorAll('polygon[style*="fill-opacity"]');
    expect(shapes).toHaveLength(2);
    expect(shapes[0]?.getAttribute("points")?.split(" ")).toHaveLength(5);
    expect(box.innerHTML).not.toContain("NaN");
    expect([...box.querySelectorAll("text")].map((x) => x.textContent)).toEqual(
      ["a", "b", "c", "d", "e"],
    );
  });
});
