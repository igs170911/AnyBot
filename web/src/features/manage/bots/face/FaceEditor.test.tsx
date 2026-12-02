import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { FaceData } from "../../../../avatar/face";
import { ITEMS, SLOTS } from "../../../../avatar/items";
import {
  eyeLabel,
  itemLabel,
  mouthLabel,
  patternLabel,
  slotLabel,
  stateName,
} from "../../../../avatar/names";
import { t } from "../../../../i18n";
import { fakeApi } from "../../../../lib/fakeApi.testutil";
import { resetToasts } from "../../../../ui/toastStore";
import { FaceEditor } from "./FaceEditor";

const START: FaceData = {
  shape: "squircle",
  accessory: null,
  color: "#ffcc00",
  eyes: "dot",
  mouth: "smile",
};

beforeEach(() => {
  localStorage.clear();
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

function open(face: FaceData = START) {
  const save = vi.fn();
  const close = vi.fn();
  const api = fakeApi({
    "GET /face-presets": { presets: [] },
    "POST /face-presets": (b: unknown) => ({ id: 1, ...(b as object) }),
  });
  render(<FaceEditor face={face} name="Ann" save={save} close={close} />);
  return { save, close, api };
}
const current = (): FaceData =>
  JSON.parse(
    screen.getByTestId("face-preview").getAttribute("data-face") ?? "{}",
  );
const tab = (id: string) =>
  fireEvent.click(
    screen.getByRole("tab", { name: t(`face.tabs.${id}` as never) }),
  );
const done = () =>
  fireEvent.click(screen.getByRole("button", { name: t("face.done") }));

describe("FaceEditor shape, colour and undo", () => {
  it("picking_a_shape_changes_the_preview_and_undo_goes_back", () => {
    const { save } = open();
    tab("shape");
    fireEvent.click(
      screen.getByLabelText(t("face.panel.shapeTile", { s: "gem" })),
    );
    expect(current().shape).toBe("gem");
    fireEvent.click(screen.getByLabelText(t("face.undo")));
    expect(current().shape).toBe("squircle");
    expect(
      (screen.getByLabelText(t("face.undo")) as HTMLButtonElement).disabled,
    ).toBe(true);
    fireEvent.click(
      screen.getByLabelText(t("face.panel.shapeTile", { s: "egg" })),
    );
    done();
    expect(save).toHaveBeenCalledOnce();
    expect(save.mock.calls[0][0]).toMatchObject({
      shape: "egg",
      color: "#ffcc00",
    });
  });

  it("cancel_and_the_x_button_close_without_saving", () => {
    const { save, close } = open();
    fireEvent.click(screen.getByRole("button", { name: t("face.cancel") }));
    fireEvent.click(screen.getByLabelText(t("face.close")));
    expect(close).toHaveBeenCalledTimes(2);
    expect(save).not.toHaveBeenCalled();
  });

  it("the_body_colour_card_takes_swatches_hex_hue_and_opacity", () => {
    open();
    tab("color");
    const card = within(
      screen.getByRole("region", {
        name: t("face.color.of", { title: t("face.body") }),
      }),
    );
    const swatches = card.getAllByRole("button", { name: /^顏色 #/ });
    fireEvent.click(swatches[1]);
    const picked = current().color;
    expect(picked).not.toBe("#ffcc00");
    const hex = card.getByLabelText(t("face.color.custom")) as HTMLInputElement;
    fireEvent.change(hex, { target: { value: "#123456" } });
    expect(current().color).toBe("#123456");
    fireEvent.change(hex, { target: { value: "zzz" } });
    expect(current().color).toBe("#123456");
    fireEvent.change(card.getByLabelText(t("face.color.hue")), {
      target: { value: "200" },
    });
    expect(current().color).not.toBe("#123456");
    fireEvent.change(card.getByLabelText(t("face.color.alpha")), {
      target: { value: "40" },
    });
    expect(current().alpha).toBe(40);
    expect(
      card.getByText(t("face.color.opacity", { n: 40 }), { exact: false }),
    ).toBeTruthy();
    fireEvent.change(card.getByLabelText(t("face.color.alpha")), {
      target: { value: "100" },
    });
    expect(current().alpha).toBeUndefined();
    const recent = card.getAllByRole("button", {
      name: new RegExp(t("face.color.recentC", { c: "" }).trim()),
    });
    expect(recent.length).toBeGreaterThan(0);
  });

  it("a_palette_tab_switches_the_swatches_and_the_eye_dropper_picks_a_colour", async () => {
    vi.stubGlobal(
      "EyeDropper",
      class {
        open = async () => ({ sRGBHex: "#00ff00" });
      },
    );
    open();
    tab("color");
    const tabs = within(
      screen.getByRole("tablist", { name: t("face.color.palette") }),
    ).getAllByRole("tab");
    fireEvent.click(tabs[1]);
    expect(tabs[1].getAttribute("aria-selected")).toBe("true");
    fireEvent.click(screen.getByLabelText(t("face.color.dropper")));
    await waitFor(() => expect(current().color).toBe("#00ff00"));
  });
});

describe("FaceEditor expressions and patterns", () => {
  it("eyes_mouth_and_blush_apply_to_idle", () => {
    open();
    tab("expr");
    fireEvent.click(
      screen.getByLabelText(
        t("face.panel.eyesTile", { name: eyeLabel("star") }),
      ),
    );
    fireEvent.click(
      screen.getByLabelText(
        t("face.panel.mouthTile", { name: mouthLabel("cat") }),
      ),
    );
    expect(current()).toMatchObject({ eyes: "star", mouth: "cat" });
    fireEvent.click(screen.getByLabelText(t("face.panel.blushOn")));
    expect(current().blush).toBeTruthy();
    const blush = within(
      screen.getByRole("region", {
        name: t("face.color.of", { title: t("face.blush") }),
      }),
    );
    fireEvent.click(blush.getAllByRole("button", { name: /^顏色 #/ })[2]);
    fireEvent.click(screen.getByLabelText(t("face.panel.blushOff")));
    expect(current().blush).toBeFalsy();
  });

  it("a_state_override_is_set_for_that_state_only_and_can_be_cleared", () => {
    open();
    tab("expr");
    fireEvent.click(screen.getByRole("button", { name: stateName("think") }));
    fireEvent.click(
      screen.getByLabelText(
        t("face.panel.eyesTile", { name: eyeLabel("wink") }),
      ),
    );
    expect(current().expr?.think?.eyes).toBe("wink");
    expect(current().eyes).toBe("dot");
    fireEvent.click(
      screen.getByRole("button", {
        name: t("face.panel.clear", { state: stateName("think") }),
      }),
    );
    expect(current().expr?.think).toBeUndefined();
  });

  it("a_pattern_gets_its_own_colour_card_and_none_removes_it", () => {
    open();
    tab("pattern");
    fireEvent.click(
      screen.getByLabelText(
        t("face.panel.patternTile", { name: patternLabel("stripes") }),
      ),
    );
    expect(current().pattern?.kind).toBe("stripes");
    const card = within(
      screen.getByRole("region", {
        name: t("face.color.of", {
          title: t("face.patternOf", { pattern: patternLabel("stripes") }),
        }),
      }),
    );
    fireEvent.click(card.getAllByRole("button", { name: /^顏色 #/ })[0]);
    expect(current().pattern?.color).toBeTruthy();
    fireEvent.click(
      screen.getByLabelText(
        t("face.panel.patternTile", { name: patternLabel("none") }),
      ),
    );
    expect(current().pattern).toBeUndefined();
  });
});

describe("FaceEditor wardrobe", () => {
  const head = ITEMS.filter((i) => i.slot === "head");
  const twoTone = ITEMS.find((i) => i.art?.some((r) => r.includes("=")));

  it("choosing_an_item_wears_it_and_the_eye_button_hides_it", () => {
    open();
    const item = head[0];
    fireEvent.click(
      screen.getByLabelText(t("face.wear.item", { name: itemLabel(item.id) })),
    );
    expect(current().worn?.head?.item).toBe(item.id);
    expect(
      screen.getByText(t("face.stage.parts", { n: 1 }), { exact: false }),
    ).toBeTruthy();
    fireEvent.click(
      screen.getByLabelText(t("face.wear.hide", { slot: slotLabel("head") })),
    );
    expect(current().worn?.head?.hide).toBe(true);
    fireEvent.click(
      screen.getByLabelText(t("face.wear.show", { slot: slotLabel("head") })),
    );
    expect(current().worn?.head?.hide).toBeFalsy();
    fireEvent.click(
      screen.getByLabelText(t("face.wear.none", { slot: slotLabel("head") })),
    );
    expect(current().worn?.head).toBeUndefined();
  });

  it("switching_slot_chips_lists_that_slots_items", () => {
    open();
    const slot = SLOTS[2];
    fireEvent.click(
      screen.getByRole("button", {
        name: t("face.wear.slotAdd", { slot: slotLabel(slot) }),
      }),
    );
    const first = ITEMS.find((i) => i.slot === slot);
    if (!first) throw new Error("no item");
    fireEvent.click(
      screen.getByLabelText(t("face.wear.item", { name: itemLabel(first.id) })),
    );
    expect(current().worn?.[slot]?.item).toBe(first.id);
    expect(
      screen.getByRole("button", {
        name: t("face.wear.slotWith", {
          slot: slotLabel(slot),
          name: itemLabel(first.id),
        }),
      }),
    ).toBeTruthy();
  });

  it("a_worn_item_has_a_colour_card_with_main_and_second_colour_tabs", () => {
    if (!twoTone) throw new Error("no two-tone item");
    open();
    fireEvent.click(
      screen.getByRole("button", {
        name: t("face.wear.slotAdd", { slot: slotLabel(twoTone.slot) }),
      }),
    );
    fireEvent.click(
      screen.getByLabelText(
        t("face.wear.item", { name: itemLabel(twoTone.id) }),
      ),
    );
    const card = () =>
      within(
        screen.getByRole("region", {
          name: t("face.color.of", { title: itemLabel(twoTone.id) }),
        }),
      );
    fireEvent.click(card().getAllByRole("button", { name: /^顏色 #/ })[0]);
    expect(current().worn?.[twoTone.slot]?.c1).toBeTruthy();
    fireEvent.click(card().getByRole("tab", { name: t("face.second") }));
    fireEvent.click(card().getAllByRole("button", { name: /^顏色 #/ })[1]);
    expect(current().worn?.[twoTone.slot]?.c2).toBeTruthy();
    fireEvent.change(card().getByLabelText(t("face.color.alpha")), {
      target: { value: "50" },
    });
    expect(current().worn?.[twoTone.slot]?.a).toBe(50);
    fireEvent.change(card().getByLabelText(t("face.color.alpha")), {
      target: { value: "100" },
    });
    expect(current().worn?.[twoTone.slot]?.a).toBeUndefined();
  });

  it("a_colour_variant_keeps_the_chosen_opacity", () => {
    open();
    fireEvent.click(
      screen.getByLabelText(
        t("face.wear.item", { name: itemLabel(head[0].id) }),
      ),
    );
    const card = within(
      screen.getByRole("region", {
        name: t("face.color.of", { title: itemLabel(head[0].id) }),
      }),
    );
    fireEvent.change(card.getByLabelText(t("face.color.alpha")), {
      target: { value: "60" },
    });
    const more = screen.getByText(
      t("face.wear.more", { slot: slotLabel("head") }),
    ).parentElement?.nextElementSibling;
    const variant = within(more as HTMLElement).getAllByRole("button")[1];
    fireEvent.click(variant);
    expect(current().worn?.head?.a).toBe(60);
    expect(current().worn?.head?.c1).toBeTruthy();
  });
});
