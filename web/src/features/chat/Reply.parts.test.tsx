import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../i18n";
import { botItem } from "../../lib/chatKit.testutil";
import type { MarginNote, StepLine } from "../../lib/chatTypes";
import { Reply } from "./Reply";

afterEach(cleanup);

const step = (id: string, at: number): StepLine => ({
  id,
  name: "read_file",
  args: { path: "/a" },
  state: "done",
  result: "ok",
  duration_ms: 1,
  seq: 1,
  at,
});

const note: MarginNote = {
  note_id: 3,
  title: "行銷策略",
  action: "add",
  version: 1,
  before: null,
  text: "前 60 天不賣",
};

function Shown(props: { margin?: MarginNote[] }) {
  const [open, setOpen] = useState(false);
  const item = botItem(1, "我先讀人設。寫好了。", {
    steps: [step("a", 6)],
  });
  return (
    <Reply
      item={item}
      shown={item}
      all={1}
      at={0}
      pick={() => {}}
      steps={open}
      onSteps={() => setOpen(!open)}
      margin={props.margin}
    />
  );
}

describe("an answer with steps", () => {
  it("shows_the_answer_alone_and_folds_what_was_said_on_the_way_with_the_steps", () => {
    render(<Shown />);
    expect(screen.getByText("寫好了。")).toBeTruthy();
    expect(screen.queryByText("我先讀人設。")).toBeNull();
    fireEvent.click(screen.getByText(t("chat.stepsLine.process", { n: 1 })));
    expect(screen.getByText("我先讀人設。")).toBeTruthy();
  });

  it("folds_what_was_noted_in_the_same_row_above_the_answer", () => {
    const { container } = render(
      <Shown margin={[note, { ...note, note_id: 4 }]} />,
    );
    const row = container.querySelector(".turn-folds");
    expect(row?.textContent).toContain(t("memory.margin.sum", { n: 2 }));
    const text = container.querySelector(".text");
    expect(
      row &&
        text &&
        row.compareDocumentPosition(text) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    expect(screen.queryByText(note.text)).toBeNull();
    fireEvent.click(screen.getByText(t("memory.margin.sum", { n: 2 })));
    expect(screen.getAllByText(note.text)).toHaveLength(2);
  });
});
