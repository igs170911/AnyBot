import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import type { Bot } from "../lib/api";
import { ChatFace } from "./ChatFace";
import { drawMouth } from "./expressions";
import { FaceGallery } from "./FaceGallery";
import { eyeLabel, mouthLabel } from "./names";
import { mix, patternFill } from "./patterns";

afterEach(cleanup);

const face = {
  shape: "squircle",
  accessory: null,
  color: "#ffc8dd",
  eyes: "dot",
  mouth: "smile",
};
const bot = (id: number, over: Partial<Bot> = {}): Bot => ({
  id,
  name: `B${id}`,
  description: "",
  instructions: "",
  face,
  pinned: false,
  sort: id,
  group_id: null,
  deleted: false,
  kind: "bot",
  members: [],
  ...over,
});

describe("ChatFace", () => {
  it("a_single_bot_is_one_pixel_face_with_no_stack", () => {
    const { container } = render(<ChatFace bot={bot(1)} bots={[]} scale={4} />);
    expect(container.querySelector(".face-stack")).toBeNull();
    expect(container.querySelector("svg")).toBeTruthy();
  });

  // FR-bot-28
  it("a_group_stacks_the_first_member_in_front_and_two_behind", () => {
    const group = bot(9, { kind: "group", members: [1, 2, 3, 4] });
    const { container } = render(
      <ChatFace
        bot={group}
        bots={[bot(1), bot(2), bot(3), bot(4)]}
        scale={4}
      />,
    );
    const stack = container.querySelector(".face-stack");
    expect(stack?.getAttribute("data-front")).toBe("1");
    expect(stack?.getAttribute("aria-label")).toBe("B9");
    expect(container.querySelectorAll(".face-stack-item")).toHaveLength(3);
  });

  it("the_speaker_comes_to_the_front", () => {
    const group = bot(9, { kind: "group", members: [1, 2] });
    const { container } = render(
      <ChatFace
        bot={group}
        bots={[bot(1), bot(2)]}
        scale={4}
        speaker={2}
        mood="think"
      />,
    );
    expect(
      container.querySelector(".face-stack")?.getAttribute("data-front"),
    ).toBe("2");
    expect(container.querySelectorAll(".face-stack-item")).toHaveLength(2);
  });

  it("members_that_are_missing_are_skipped_and_none_left_shows_the_group_face", () => {
    const group = bot(9, { kind: "group", members: [1, 5] });
    const some = render(<ChatFace bot={group} bots={[bot(1)]} scale={4} />);
    expect(some.container.querySelectorAll(".face-stack-item")).toHaveLength(1);
    some.unmount();
    const none = render(<ChatFace bot={group} bots={[]} scale={4} />);
    expect(none.container.querySelector(".face-stack")).toBeNull();
    expect(none.container.querySelector("svg")).toBeTruthy();
  });
});

describe("FaceGallery", () => {
  it("renders_every_look_expression_and_item_section", () => {
    const { container, getByTestId } = render(<FaceGallery />);
    expect(getByTestId("gal-looks").children.length).toBeGreaterThan(3);
    expect(getByTestId("gal-eyes").children).toHaveLength(11);
    expect(getByTestId("gal-items").children.length).toBeGreaterThan(5);
    expect(container.querySelectorAll("figure").length).toBeGreaterThan(40);
  });
});

describe("patterns", () => {
  const ctx = {
    x: 3,
    y: 5,
    top: 2,
    bottom: 12,
    fill: "#808080",
    base: "#808080",
  };
  it("mix_blends_two_colours", () => {
    expect(mix("#000000", "#ffffff", 0.5)).toBe("#808080");
    expect(mix("#102030", "#102030", 0.9)).toBe("#102030");
  });
  it("stripes_hit_every_third_row", () => {
    expect(patternFill("stripes", { ...ctx, y: 5 })).toBe(
      mix("#808080", "#ffffff", 0.75),
    );
    expect(patternFill("stripes", { ...ctx, y: 6 })).toBe("#808080");
  });
  it("gradient_runs_from_base_to_the_colour_down_the_body", () => {
    expect(patternFill("gradient", { ...ctx, y: 2, color: "#ffffff" })).toBe(
      "#808080",
    );
    expect(patternFill("gradient", { ...ctx, y: 12, color: "#ffffff" })).toBe(
      "#ffffff",
    );
  });
  it("drip_paints_the_bottom_rows_of_some_columns", () => {
    expect(patternFill("drip", { ...ctx, x: 1, y: 12, color: "#123456" })).toBe(
      "#123456",
    );
    expect(patternFill("drip", { ...ctx, x: 1, y: 3 })).toBe("#808080");
  });
  it("check_sticker_holo_camo_change_some_cells_and_unknown_kinds_none", () => {
    const cells = [...Array(16).keys()].flatMap((x) =>
      [...Array(16).keys()].map((y) => ({ ...ctx, x, y })),
    );
    for (const kind of ["check", "sticker", "holo", "camo"]) {
      const out = new Set(cells.map((c) => patternFill(kind, c)));
      expect(out.size).toBeGreaterThan(1);
    }
    expect(patternFill("none", ctx)).toBe("#808080");
    expect(patternFill("whatever", ctx)).toBe("#808080");
  });
});

describe("expressions", () => {
  it("the_labels_of_eyes_and_mouths_are_translated", () => {
    expect(eyeLabel("dot")).toBeTruthy();
    expect(mouthLabel("smile")).toBeTruthy();
    expect(typeof drawMouth).toBe("function");
  });
});
