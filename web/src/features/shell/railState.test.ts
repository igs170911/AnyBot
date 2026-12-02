import { describe, expect, it } from "vitest";
import type { Bot, Group } from "../../lib/api";
import { railOrder, sectionsOf } from "./railState";

const face = { shape: "squircle", accessory: null, color: "#888888" };
const bot = (id: number, over: Partial<Bot> = {}): Bot => ({
  id,
  name: `b${id}`,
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
const group = (id: number): Group => ({ id, name: `g${id}`, sort: id });

describe("sectionsOf", () => {
  it("rail_sections_split_bots", () => {
    const s = sectionsOf(
      [
        bot(1, { pinned: true, group_id: 5 }),
        bot(2),
        bot(3, { group_id: 5, last_active_ms: 10 }),
        bot(4, { group_id: 5, last_active_ms: 20 }),
        bot(5, { group_id: 99 }),
      ],
      [group(5), group(6)],
    );
    // pinned Bots live in the grid only; an unknown section counts as none
    expect(s.loose.map((b) => b.id)).toEqual([2, 5]);
    expect(s.groups[0]?.bots.map((b) => b.id)).toEqual([4, 3]);
    // an empty section is still there
    expect(s.groups[1]?.bots).toEqual([]);
  });
});

describe("railOrder", () => {
  it("rail_order_for_ctrl_digits", () => {
    const order = railOrder(
      [
        bot(1, { group_id: 5, last_active_ms: 5 }),
        bot(2, { pinned: true }),
        bot(3),
        bot(4, { group_id: 5, last_active_ms: 9 }),
      ],
      [group(5)],
    );
    expect(order.map((b) => b.id)).toEqual([2, 3, 4, 1]);
  });
});
