import { describe, expect, it } from "vitest";
import { type MentionBot, splitMentions } from "./mentions";

const bots: MentionBot[] = [
  { id: 1, name: "小研", gone: false },
  { id: 2, name: "小研究員", gone: false },
  { id: 3, name: "Lee", gone: false },
  { id: 4, name: "舊", gone: true },
];

describe("splitMentions", () => {
  it("finds a known Bot", () => {
    const p = splitMentions("hi @小研 ok", bots);
    expect(p).toEqual(["hi ", { text: "@小研", bot: bots[0] }, " ok"]);
  });
  it("leaves unknown names alone", () => {
    expect(splitMentions("hi @nobody", bots)).toEqual(["hi @nobody"]);
  });
  it("prefers the longest name", () => {
    const p = splitMentions("@小研究員 來", bots);
    expect(p[0]).toEqual({ text: "@小研究員", bot: bots[1] });
  });
  it("ignores case and needs a Latin word edge", () => {
    expect(splitMentions("@lee!", bots)[0]).toEqual({
      text: "@lee",
      bot: bots[2],
    });
    expect(splitMentions("@leeroy", bots)).toEqual(["@leeroy"]);
  });
  it("skips emails and keeps deleted Bots marked", () => {
    expect(splitMentions("a@Lee", bots)).toEqual(["a@Lee"]);
    const p = splitMentions("@舊", bots);
    expect(p[0]).toMatchObject({ bot: { gone: true } });
  });
});
