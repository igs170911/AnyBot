import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { BookmarkPlus } from "lucide-react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { ReplyActions } from "./ReplyActions";

afterEach(cleanup);

describe("ReplyActions", () => {
  it("shows a one-click copy and save buttons with copied feedback", () => {
    const save = vi.fn();
    const label = t("chat.menu.saveNote");
    const onCopy = vi.fn();
    render(
      <ReplyActions
        items={[{ key: "saveNote", icon: BookmarkPlus, label, run: save }]}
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
    fireEvent.click(screen.getByRole("button", { name: label }));
    expect(save).toHaveBeenCalledTimes(1);
    const btn = screen.getByRole("button", { name: t("chat.menu.copy") });
    fireEvent.click(btn);
    expect(onCopy).toHaveBeenCalledTimes(1);
    expect(
      screen.getByRole("button", { name: t("ui.md.copied") }),
    ).toBeTruthy();
  });
});
