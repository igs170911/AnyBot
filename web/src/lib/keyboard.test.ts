import fc from "fast-check";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { covered, seenHeight, watchKeyboard } from "./keyboard";

const PAGE = 800;

/** What an iPhone does: the keyboard changes only what is seen, and pushes the page up. */
function phone() {
  const seen = Object.assign(new EventTarget(), {
    height: PAGE,
    scale: 1,
    offsetTop: 0,
  });
  vi.stubGlobal("visualViewport", seen);
  const scrollTo = vi.fn(() => {
    seen.offsetTop = 0;
  });
  vi.stubGlobal("scrollTo", scrollTo);
  const change = (to: Partial<typeof seen>, kind = "resize") => {
    Object.assign(seen, to);
    seen.dispatchEvent(new Event(kind));
  };
  return { change, scrollTo };
}
const kb = () => document.documentElement.style.getPropertyValue("--kb");

describe("the phone's keyboard", () => {
  let stop = () => {};
  beforeEach(() => {
    vi.spyOn(document.documentElement, "clientHeight", "get").mockReturnValue(
      PAGE,
    );
    document.body.innerHTML = '<div class="app"><textarea></textarea></div>';
  });
  afterEach(() => {
    stop();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    document.body.innerHTML = "";
  });

  it("the_frame_ends_at_the_keyboard_and_comes_back", () => {
    const { change } = phone();
    stop = watchKeyboard();
    change({ height: 460 });
    expect(kb()).toBe("340px");
    expect(seenHeight()).toBe(460);
    change({ height: PAGE });
    expect(kb()).toBe("0px");
    expect(seenHeight()).toBe(window.innerHeight);
  });

  it("a_page_the_keyboard_pushed_up_is_put_back", () => {
    const { change, scrollTo } = phone();
    stop = watchKeyboard();
    change({ height: 460 });
    expect(scrollTo).not.toHaveBeenCalled();
    change({ offsetTop: 120 }, "scroll");
    expect(scrollTo).toHaveBeenCalledExactlyOnceWith(0, 0);
  });

  it("moving_around_a_zoomed_page_is_left_alone", () => {
    const { change, scrollTo } = phone();
    stop = watchKeyboard();
    change({ height: 400, scale: 2, offsetTop: 90 });
    expect(kb()).toBe("");
    expect(scrollTo).not.toHaveBeenCalled();
  });

  it("the_field_being_typed_in_is_brought_above_the_keyboard", () => {
    const { change } = phone();
    const show = vi.fn();
    const box = document.querySelector("textarea") as HTMLTextAreaElement;
    box.scrollIntoView = show;
    box.focus();
    stop = watchKeyboard();
    change({ height: 460 });
    change({ height: 460 });
    expect(show).toHaveBeenCalledTimes(1);
  });

  it("login_and_setup_scroll_by_themselves", () => {
    document.body.innerHTML = '<main class="auth"><input></main>';
    const { change, scrollTo } = phone();
    stop = watchKeyboard();
    change({ height: 460, offsetTop: 120 });
    expect(kb()).toBe("");
    expect(scrollTo).not.toHaveBeenCalled();
  });

  it("zooming_never_counts_as_a_keyboard", () => {
    fc.assert(
      fc.property(
        fc.integer({ min: 300, max: 1400 }),
        fc.double({ min: 1, max: 5, noNaN: true }),
        fc.integer({ min: 100, max: 280 }),
        (page, scale, keys) => {
          expect(covered(page, { height: page / scale, scale })).toBe(0);
          expect(covered(page, { height: (page - keys) / scale, scale })).toBe(
            keys,
          );
        },
      ),
    );
  });
});
