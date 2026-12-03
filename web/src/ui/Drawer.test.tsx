import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { Drawer } from "./Drawer";

afterEach(cleanup);

describe("Drawer", () => {
  it("shows_its_title_body_and_foot_and_closes_by_the_button_and_by_escape", () => {
    const onClose = vi.fn();
    render(
      <Drawer title="抽屜" onClose={onClose} foot={<span>腳</span>}>
        <p>內容</p>
      </Drawer>,
    );
    expect(screen.getByRole("complementary", { name: "抽屜" })).toBeTruthy();
    expect(screen.getByText("內容")).toBeTruthy();
    expect(screen.getByText("腳")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("common.close") }));
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it("escape_does_nothing_while_a_dialog_is_open_above_it", () => {
    const onClose = vi.fn();
    render(
      <>
        <Drawer title="抽屜" onClose={onClose}>
          x
        </Drawer>
        <div className="overlay" />
      </>,
    );
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).not.toHaveBeenCalled();
  });
});
