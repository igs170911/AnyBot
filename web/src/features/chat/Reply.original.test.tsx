import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../i18n";
import type { BotItem } from "../../lib/api";
import { botItem } from "../../lib/chatKit.testutil";
import { Reply } from "./Reply";

function Shown({ item }: { item: BotItem }) {
  const [open, setOpen] = useState(false);
  return (
    <Reply
      item={item}
      shown={item}
      all={1}
      at={0}
      pick={() => {}}
      steps={open}
      onSteps={() => setOpen(!open)}
    />
  );
}

afterEach(cleanup);

const show = (over: object) => {
  const item = botItem(1, "這是軟體", over);
  render(<Shown item={item} />);
};

describe("an answer the rules changed", () => {
  // FR-rule-6
  it("shows_the_original_on_request", () => {
    show({ original: "这是软件" });
    expect(screen.queryByText("这是软件")).toBeNull();
    // the original sits in 「看過程」 with the rest of how the answer came about
    fireEvent.click(screen.getByText(t("chat.stepsLine.view")));
    fireEvent.click(screen.getByText(t("chat.msg.original")));
    expect(screen.getByText("这是软件")).toBeTruthy();
  });

  it("offers_nothing_when_nothing_was_changed", () => {
    show({});
    expect(screen.queryByText(t("chat.msg.original"))).toBeNull();
  });
});
