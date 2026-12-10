import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { UserRow } from "./UserRow";

afterEach(cleanup);

// FR-chat-18
it("shows the emoji the Bot put on the message, as pills that are not the person's", () => {
  const { container } = render(
    <UserRow text="嗨" botReactions={["👍", "🎉"]} seq={1} noReply={false} />,
  );
  expect(screen.getAllByRole("img").map((e) => e.textContent)).toEqual([
    "👍1",
    "🎉1",
  ]);
  expect(container.querySelectorAll(".react.mine")).toHaveLength(0);
  expect(container.querySelectorAll("button.react")).toHaveLength(0);
});

it("shows nothing when the Bot did not react", () => {
  const { container } = render(<UserRow text="嗨" seq={1} noReply={false} />);
  expect(container.querySelector(".reacts")).toBeNull();
});
