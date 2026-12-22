import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { Dialog } from "./Dialog";

afterEach(cleanup);

describe("Dialog", () => {
  it("shows_cancel_and_confirm_by_default", () => {
    const onClose = vi.fn();
    const onClick = vi.fn();
    render(
      <Dialog title="T" onClose={onClose} confirm={{ label: "Go", onClick }} />,
    );
    fireEvent.click(screen.getByText("Go"));
    fireEvent.click(screen.getByText(t("common.cancel")));
    expect(onClick).toHaveBeenCalledOnce();
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("a_footer_replaces_the_buttons_and_wide_widens_the_box", () => {
    render(
      <Dialog title="T" onClose={() => undefined} wide footer={<b>mine</b>} />,
    );
    expect(screen.getByText("mine")).toBeTruthy();
    expect(screen.queryByText(t("common.cancel"))).toBeNull();
    expect(screen.getByRole("dialog").className).toBe("dialog wide");
  });

  it("escape_closes", () => {
    const onClose = vi.fn();
    render(<Dialog title="T" onClose={onClose} />);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("an escape that only drops the word being typed keeps the dialog open", () => {
    const onClose = vi.fn();
    render(<Dialog title="T" onClose={onClose} />);
    for (const ime of [{ isComposing: true }, { keyCode: 229 }])
      fireEvent.keyDown(document, { key: "Escape", ...ime });
    expect(onClose).not.toHaveBeenCalled();
  });
});
