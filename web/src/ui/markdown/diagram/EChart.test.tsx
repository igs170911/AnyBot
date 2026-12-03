import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { Markdown } from "../Markdown";
import { readChart } from "./EChart";
import { FakeResizeObserver, fireResize } from "./testRo.testutil";

const chart = vi.hoisted(() => ({
  setOption: vi.fn(),
  resize: vi.fn(),
  dispose: vi.fn(),
  getDataURL: vi.fn(() => "data:image/png;base64,AA=="),
}));
const init = vi.hoisted(() => vi.fn((..._args: unknown[]) => chart));
vi.mock("echarts/core", () => ({ use: vi.fn(), init }));

beforeAll(() => {
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  delete document.documentElement.dataset.theme;
});

const bars =
  '```chart\n{"xAxis":{"type":"category","data":["一","二"]},"yAxis":{},"series":[{"type":"bar","data":[3,5]}]}\n```';

describe("chart", () => {
  // FR-chat-27
  it("draws_the_option_with_hover_numbers_and_the_token_theme", async () => {
    const { container } = render(<Markdown text={bars} />);
    await waitFor(() => expect(chart.setOption).toHaveBeenCalled());
    const [option, replace] = chart.setOption.mock.calls[0] as unknown as [
      { tooltip: { trigger: string } },
      boolean,
    ];
    expect(option.tooltip.trigger).toBe("axis");
    expect(replace).toBe(true);
    expect(init.mock.calls[0]?.[1]).toMatchObject({
      backgroundColor: "transparent",
    });
    expect(screen.getByRole("figure", { name: "圖表" })).toBeTruthy();
    const box = container.querySelector(".md-chart") as HTMLElement;
    Object.defineProperty(box, "clientWidth", { value: 300 });
    act(() => fireResize());
    expect(chart.resize).toHaveBeenCalled();
    cleanup();
    expect(chart.dispose).toHaveBeenCalled();
  });

  it("follows_a_theme_change_live", async () => {
    document.documentElement.dataset.theme = "light";
    render(<Markdown text={bars} />);
    await waitFor(() => expect(init).toHaveBeenCalledTimes(1));
    await act(async () => {
      document.documentElement.dataset.theme = "dark";
      await Promise.resolve();
    });
    await waitFor(() => expect(init).toHaveBeenCalledTimes(2));
    expect(init.mock.calls[1]?.[1]).toMatchObject({ darkMode: true });
    expect(chart.dispose).toHaveBeenCalledTimes(1);
  });

  it("saves_as_a_png", async () => {
    const click = vi
      .spyOn(HTMLAnchorElement.prototype, "click")
      .mockImplementation(() => undefined);
    render(<Markdown text={bars} />);
    await waitFor(() => expect(chart.setOption).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "存成圖片" }));
    expect(chart.getDataURL).toHaveBeenCalledWith(
      expect.objectContaining({ type: "png", pixelRatio: 2 }),
    );
    expect(click).toHaveBeenCalled();
    chart.getDataURL.mockReturnValueOnce("");
    fireEvent.click(screen.getByRole("button", { name: "存成圖片" }));
    expect(click).toHaveBeenCalledTimes(1);
    click.mockRestore();
  });

  it("turns_a_mermaid_pie_into_a_chart", async () => {
    render(<Markdown text={'```mermaid\npie\n  "甲" : 3\n  "乙" : 1\n```'} />);
    await waitFor(() => expect(chart.setOption).toHaveBeenCalled());
    const [option] = chart.setOption.mock.calls[0] as unknown as [
      { series: { type: string }[] },
    ];
    expect(option.series[0]?.type).toBe("pie");
  });

  it("shows_the_source_and_a_reason_when_it_cannot_draw", async () => {
    render(<Markdown text={"```chart\n{oops\n```"} />);
    expect(await screen.findByText(/^圖畫不出來：/)).toBeTruthy();
    cleanup();
    chart.setOption.mockImplementationOnce(() => {
      throw new Error("broken option");
    });
    render(<Markdown text={bars} />);
    expect(await screen.findByText("圖畫不出來：broken option")).toBeTruthy();
  });

  it("names_series_types_it_does_not_bundle", () => {
    expect(readChart("chart", '{"series":[{"type":"sankey"}]}')).toEqual({
      error: "series.type: sankey",
    });
    expect(
      readChart("chart", '{"series":{"type":"line","data":[1]}}'),
    ).toHaveProperty("option");
  });
});
