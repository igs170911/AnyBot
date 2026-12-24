import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { Markdown } from "./Markdown";

afterEach(cleanup);

describe("images", () => {
  // FR-chat-26
  it("shows_same_origin_images_and_holds_back_external_ones", () => {
    const { container } = render(
      <Markdown
        text={
          "![內](/api/files/a.png)\n\n![外](https://pics.example.net/b.png)"
        }
      />,
    );
    const imgs = container.querySelectorAll("img");
    expect(imgs.length).toBe(1);
    expect(imgs[0]?.getAttribute("src")).toBe("/api/files/a.png");
    const card = screen.getByText(/外部圖片 · pics.example.net · 點一下載入/);
    fireEvent.click(card);
    expect(container.querySelectorAll("img").length).toBe(2);
    expect(
      container.querySelector("img[src='https://pics.example.net/b.png']"),
    ).not.toBeNull();
  });

  it("leaves_the_words_when_a_picture_is_gone", () => {
    const { container } = render(
      <Markdown text="![藍色檯燈](/api/pictures/ab)" />,
    );
    fireEvent.error(container.querySelector("img") as HTMLElement);
    expect(container.querySelector("img")).toBeNull();
    expect(screen.getByText("藍色檯燈")).toBeTruthy();
  });

  // FR-chat-26
  it("lightbox_opens_switches_and_closes_with_keys", () => {
    const { container } = render(
      <Markdown text={"![一](/api/a.png)\n\n![二](/api/b.png)"} />,
    );
    fireEvent.click(container.querySelector(".md-img-btn") as HTMLElement);
    const lb = () =>
      document.querySelector(".md-lightbox img")?.getAttribute("src");
    expect(lb()).toBe("/api/a.png");
    fireEvent.keyDown(window, { key: "ArrowRight" });
    expect(lb()).toBe("/api/b.png");
    fireEvent.keyDown(window, { key: "ArrowLeft" });
    expect(lb()).toBe("/api/a.png");
    fireEvent.keyDown(window, { key: "Escape" });
    expect(document.querySelector(".md-lightbox")).toBeNull();
  });
});
