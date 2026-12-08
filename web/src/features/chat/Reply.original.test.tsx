import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../i18n";
import { botItem } from "../../lib/chatKit.testutil";
import { Reply } from "./Reply";

afterEach(cleanup);

const show = (over: object) => {
  const item = botItem(1, "這是軟體", over);
  render(<Reply item={item} shown={item} all={1} at={0} pick={() => {}} />);
};

describe("an answer the rules changed", () => {
  // FR-rule-6
  it("shows_the_original_on_request", () => {
    show({ original: "这是软件" });
    expect(screen.queryByText("这是软件")).toBeNull();
    fireEvent.click(screen.getByText(t("chat.msg.original")));
    expect(screen.getByText("这是软件")).toBeTruthy();
  });

  it("offers_nothing_when_nothing_was_changed", () => {
    show({});
    expect(screen.queryByText(t("chat.msg.original"))).toBeNull();
  });
});
