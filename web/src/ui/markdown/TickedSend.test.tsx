import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { Markdown } from "./Markdown";
import { WidgetActions } from "./widget/WidgetActions";

afterEach(cleanup);
const LIST = "- [ ] 改標題\n  - [ ] 副標\n- [x] 已經好了\n- [ ] 換圖";
const tick = (name: string) =>
  fireEvent.click(screen.getByRole("checkbox", { name }));

describe("TickedSend", () => {
  it("sends_back_only_what_the_person_ticked", () => {
    const send = vi.fn();
    render(
      <WidgetActions.Provider value={{ send }}>
        <Markdown text={LIST} />
      </WidgetActions.Provider>,
    );
    expect(screen.queryByRole("button")).toBeNull();
    tick("換圖");
    tick("改標題");
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.md.tickedSend", { n: 2 }) }),
    );
    expect(send.mock.calls).toEqual([
      [`${t("ui.md.tickedHead")}\n- 改標題\n- 換圖`],
    ]);
    // sent: the button is gone until something else is ticked
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("offers_nothing_where_no_message_can_be_sent", () => {
    render(<Markdown text={LIST} />);
    tick("換圖");
    expect(screen.queryByRole("button")).toBeNull();
  });
});
