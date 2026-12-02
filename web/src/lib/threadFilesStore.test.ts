import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import {
  closeThreadFiles,
  openThreadFiles,
  useThreadFilesOpen,
} from "./threadFilesStore";

describe("thread files drawer state", () => {
  it("opens_and_closes_for_everyone_watching", () => {
    const { result } = renderHook(() => useThreadFilesOpen());
    expect(result.current).toBe(false);
    act(() => openThreadFiles());
    expect(result.current).toBe(true);
    act(() => closeThreadFiles());
    expect(result.current).toBe(false);
  });
});
