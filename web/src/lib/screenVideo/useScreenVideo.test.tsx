import { act, cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { FakeRtc } from "./fakeRtc.testutil";
import { useScreenVideo } from "./useScreenVideo";

const post = vi.fn();
vi.mock("../request", () => ({
  request: (...a: unknown[]) => post(...a),
}));

function Probe({ on }: { on: boolean }) {
  const v = useScreenVideo(3, on);
  return (
    <div>
      <video ref={v.ref} data-testid="v" muted />
      <p>{v.size ? `${v.size.w}x${v.size.h}` : "no picture"}</p>
      <p>{v.error ?? "no error"}</p>
    </div>
  );
}

beforeEach(() => {
  FakeRtc.made.length = 0;
  post.mockReset();
  vi.stubGlobal("RTCPeerConnection", FakeRtc);
  vi.stubGlobal(
    "MediaStream",
    class {
      constructor(public tracks: unknown[]) {}
    },
  );
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("useScreenVideo", () => {
  // FR-scr-14
  it("offers_the_video_takes_the_answer_plays_the_track_and_tells_its_size", async () => {
    post.mockResolvedValue({ sdp: "answer" });
    const { container, getByText } = render(<Probe on />);
    await waitFor(() => expect(FakeRtc.made[0]?.remote?.sdp).toBe("answer"));
    expect(post).toHaveBeenCalledWith("POST", "/machines/3/screen/stream", {
      sdp: "offer-sdp",
    });
    const el = container.querySelector("video") as HTMLVideoElement;
    el.play = vi.fn(() => Promise.resolve());
    const receiver: { jitterBufferTarget?: number } = {};
    act(() => {
      FakeRtc.made[0]?.ontrack?.({ receiver, track: {}, streams: [] });
    });
    expect(receiver.jitterBufferTarget).toBe(0);
    expect(el.srcObject).not.toBeNull();
    Object.defineProperty(el, "videoWidth", { value: 800 });
    Object.defineProperty(el, "videoHeight", { value: 450 });
    act(() => {
      el.dispatchEvent(new Event("resize"));
    });
    expect(getByText("800x450")).toBeTruthy();
  });

  it("says_why_when_the_server_refuses_and_tries_again_later", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    post.mockRejectedValueOnce(new Error("no encoder"));
    post.mockResolvedValue({ sdp: "answer" });
    const { getByText } = render(<Probe on />);
    await waitFor(() => expect(getByText("no encoder")).toBeTruthy());
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3100);
    });
    await waitFor(() => expect(FakeRtc.made.length).toBe(2));
    await waitFor(() => expect(FakeRtc.made[1]?.remote?.sdp).toBe("answer"));
    expect(getByText("no error")).toBeTruthy();
  });

  it("connects_again_when_the_connection_fails_and_closes_when_it_is_not_wanted", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    post.mockResolvedValue({ sdp: "answer" });
    const { rerender } = render(<Probe on />);
    await waitFor(() => expect(FakeRtc.made[0]?.remote).not.toBeNull());
    const first = FakeRtc.made[0] as FakeRtc;
    first.connectionState = "connected";
    act(() => first.onconnectionstatechange?.());
    first.connectionState = "failed";
    act(() => first.onconnectionstatechange?.());
    expect(first.closed).toBe(true);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1100);
    });
    await waitFor(() => expect(FakeRtc.made.length).toBe(2));
    rerender(<Probe on={false} />);
    expect(FakeRtc.made[1]?.closed).toBe(true);
    expect(FakeRtc.made.length).toBe(2);
  });

  it("reconnects_when_ice_fails_and_reports_timeout_if_no_frame_arrives", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    post.mockResolvedValue({ sdp: "answer" });
    const { getByText } = render(<Probe on />);
    await waitFor(() => expect(FakeRtc.made[0]?.remote).not.toBeNull());
    const first = FakeRtc.made[0] as FakeRtc;
    first.iceConnectionState = "failed";
    act(() => first.oniceconnectionstatechange?.());
    expect(first.closed).toBe(true);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3100);
    });
    await waitFor(() => expect(FakeRtc.made.length).toBe(2));
    await waitFor(() => expect(FakeRtc.made[1]?.remote).not.toBeNull());
    // When ICE stays stuck without any frame, surface the UDP timeout hint and retry.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(12_100);
    });
    expect(getByText(t("threads.live.streamTimeout"))).toBeTruthy();
    expect(FakeRtc.made[1]?.closed).toBe(true);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3100);
    });
    await waitFor(() => expect(FakeRtc.made.length).toBe(3));
  });

  it("detects_size_on_loadeddata_and_resumes_paused_playback", async () => {
    post.mockResolvedValue({ sdp: "answer" });
    const { container, getByText } = render(<Probe on />);
    await waitFor(() => expect(FakeRtc.made[0]?.remote).not.toBeNull());
    const el = container.querySelector("video") as HTMLVideoElement;
    const play = vi.fn(() => Promise.resolve());
    el.play = play;
    Object.defineProperty(el, "paused", { value: true, configurable: true });
    Object.defineProperty(el, "videoWidth", {
      value: 1280,
      configurable: true,
    });
    Object.defineProperty(el, "videoHeight", {
      value: 720,
      configurable: true,
    });
    act(() => {
      el.dispatchEvent(new Event("loadeddata"));
    });
    expect(getByText("1280x720")).toBeTruthy();
    await waitFor(() => expect(play).toHaveBeenCalled());
  });
});
