import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { ReplyActions } from "./ReplyActions";

afterEach(cleanup);

describe("ReplyActions", () => {
  it("shows a one-click copy button with copied feedback", () => {
    const onCopy = vi.fn();
    render(
      <ReplyActions
        items={[]}
        info=""
        at={Date.now()}
        mine={[]}
        menu={false}
        setMenu={() => {}}
        picker={false}
        setPicker={() => {}}
        onCopy={onCopy}
        onReact={() => {}}
      />,
    );
    const btn = screen.getByRole("button", { name: t("chat.menu.copy") });
    fireEvent.click(btn);
    expect(onCopy).toHaveBeenCalledTimes(1);
    expect(
      screen.getByRole("button", { name: t("ui.md.copied") }),
    ).toBeTruthy();
  });
});
