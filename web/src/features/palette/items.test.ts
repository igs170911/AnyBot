import { describe, expect, it } from "vitest";
import { bot } from "../../lib/fixtures.testutil";
import { botItems } from "./items";

describe("botItems search", () => {
  // FR-bot-2
  it("matches_the_description_after_the_name_matches", () => {
    const bots = [
      bot(1, { name: "Scribe", description: "writes invoices" }),
      bot(2, { name: "Invoice helper" }),
      bot(3, { name: "Other" }),
    ];
    const keys = botItems(bots, "invoice", () => {}).map((i) => i.key);
    expect(keys).toEqual(["bot2", "bot1"]);
  });
});
