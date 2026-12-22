import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { ServerEvent } from "../../lib/api";
import * as eventStream from "../../lib/eventStream";
import type {
  SpeechRecognitionErrorEventLike,
  SpeechRecognitionEventLike,
  SpeechRecognitionLike,
} from "../../lib/voice/speechIn";
import { Button } from "../../ui/Button";
import { useVoiceChat } from "./useVoiceChat";
import { VoiceBar } from "./VoiceBar";

class FakeUtterance {
  text: string;
  lang = "";
  rate = 1;
  onend: (() => void) | null = null;
  onerror: (() => void) | null = null;
  constructor(text: string) {
    this.text = text;
  }
}

class FakeRecognition implements SpeechRecognitionLike {
  static last: FakeRecognition | null = null;
  continuous = false;
  interimResults = false;
  lang = "";
  onresult: ((e: SpeechRecognitionEventLike) => void) | null = null;
  onerror: ((e: SpeechRecognitionErrorEventLike) => void) | null = null;
  onend: (() => void) | null = null;
  started = 0;
  aborted = 0;
  constructor() {
    FakeRecognition.last = this;
  }
  start() {
    this.started += 1;
  }
  stop() {}
  abort() {
    this.aborted += 1;
  }
}

function Harness({
  threadId = 42,
  running = false,
  onSend = () => {},
  onStop = () => {},
}: {
  threadId?: number | null;
  running?: boolean;
  onSend?: (text: string, mode: "queue" | "now") => void;
  onStop?: () => void;
}) {
  const voice = useVoiceChat({ threadId, running, onSend, onStop });
  return (
    <div>
      <Button onClick={voice.toggle}>toggle-voice</Button>
      <VoiceBar voice={voice} />
    </div>
  );
}

function setupSpeech() {
  const spoken: FakeUtterance[] = [];
  const cancel = vi.fn();
  vi.stubGlobal("SpeechSynthesisUtterance", FakeUtterance);
  Object.defineProperty(window, "speechSynthesis", {
    configurable: true,
    value: {
      speak: vi.fn((u: FakeUtterance) => spoken.push(u)),
      cancel,
    },
  });
  Object.defineProperty(window, "isSecureContext", {
    configurable: true,
    value: true,
  });
  vi.stubGlobal("SpeechRecognition", FakeRecognition);
  return { spoken, cancel };
}

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  FakeRecognition.last = null;
});

describe("VoiceBar + useVoiceChat", () => {
  it("listens, auto-sends utterance, speaks streaming text.delta, and interrupts cleanly", () => {
    vi.useFakeTimers();
    const { spoken, cancel } = setupSpeech();
    let emit: ((e: ServerEvent) => void) | undefined;
    vi.spyOn(eventStream, "onServerEvent").mockImplementation((fn) => {
      emit = fn;
      return () => {
        emit = undefined;
      };
    });

    const onSend = vi.fn();
    const onStop = vi.fn();
    const { rerender } = render(
      <Harness running={false} onSend={onSend} onStop={onStop} />,
    );

    fireEvent.click(screen.getByText("toggle-voice"));
    expect(screen.getByText(t("chat.voice.listening"))).toBeTruthy();

    // User speaks; silence auto-commits utterance
    act(() => {
      FakeRecognition.last?.onresult?.({
        resultIndex: 0,
        results: {
          length: 1,
          0: { isFinal: true, length: 1, 0: { transcript: "今天天氣如何" } },
        },
      });
    });
    expect(screen.getByText("今天天氣如何")).toBeTruthy();
    act(() => {
      vi.advanceTimersByTime(1200);
    });
    expect(onSend).toHaveBeenCalledWith("今天天氣如何", "queue");

    // Bot starts streaming response
    rerender(<Harness running={true} onSend={onSend} onStop={onStop} />);
    expect(screen.getByText(t("chat.voice.thinking"))).toBeTruthy();

    act(() => {
      emit?.({
        seq: 10,
        at_ms: 1,
        kind: "text.delta",
        actor: "bot",
        client_id: null,
        thread_id: 42,
        turn_id: 1,
        bot_id: 1,
        body: { text: "今天台北晴天。氣溫很舒服！" },
      });
    });
    expect(spoken).toHaveLength(1);
    expect(spoken[0].text).toBe("今天台北晴天。");
    expect(screen.getByText(t("chat.voice.speaking"))).toBeTruthy();

    // Interrupt button cancels speech and stops the running turn
    fireEvent.click(
      screen.getByRole("button", { name: t("chat.voice.interrupt") }),
    );
    expect(cancel).toHaveBeenCalled();
    expect(onStop).toHaveBeenCalledTimes(1);
  });

  it.each(["not-allowed", "audio-capture"])(
    "a microphone that cannot be used (%s) is said, and it no longer claims to listen",
    (error) => {
      setupSpeech();
      vi.spyOn(eventStream, "onServerEvent").mockImplementation(() => () => {});
      render(<Harness running={false} />);
      fireEvent.click(screen.getByText("toggle-voice"));
      act(() => FakeRecognition.last?.onerror?.({ error }));
      expect(screen.getByText(t("chat.voice.micDenied"))).toBeTruthy();
      expect(screen.queryByText(t("chat.voice.listening"))).toBeNull();
    },
  );

  it("shows HTTPS guidance link on insecure LAN origins while keeping TTS active", () => {
    setupSpeech();
    Object.defineProperty(window, "isSecureContext", {
      configurable: true,
      value: false,
    });
    vi.spyOn(eventStream, "onServerEvent").mockImplementation(() => () => {});

    render(<Harness running={false} />);
    fireEvent.click(screen.getByText("toggle-voice"));

    expect(screen.getByText(t("chat.voice.needHttps"))).toBeTruthy();
    expect(
      screen
        .getByRole("link", { name: t("chat.voice.openHttps") })
        .getAttribute("href"),
    ).toBe("#/manage/system");
  });

  it("supports hands-free barge-in when headphone toggle is enabled", () => {
    const { spoken, cancel } = setupSpeech();
    let emit: ((e: ServerEvent) => void) | undefined;
    vi.spyOn(eventStream, "onServerEvent").mockImplementation((fn) => {
      emit = fn;
      return () => {
        emit = undefined;
      };
    });

    render(<Harness running={false} />);
    fireEvent.click(screen.getByText("toggle-voice"));
    // Enable headphone hands-free barge-in
    fireEvent.click(
      screen.getByRole("switch", { name: t("chat.voice.bargeIn") }),
    );

    act(() => {
      emit?.({
        seq: 11,
        at_ms: 2,
        kind: "text.delta",
        actor: "bot",
        client_id: null,
        thread_id: 42,
        turn_id: 1,
        bot_id: 1,
        body: { text: "正在朗讀長回覆。" },
      });
    });
    expect(spoken).toHaveLength(1);
    expect(screen.getByText(t("chat.voice.speaking"))).toBeTruthy();

    // Speaking while barge-in is enabled immediately cancels Bot TTS
    act(() => {
      FakeRecognition.last?.onresult?.({
        resultIndex: 0,
        results: {
          length: 1,
          0: { isFinal: false, length: 1, 0: { transcript: "等等" } },
        },
      });
    });
    expect(cancel).toHaveBeenCalled();
  });

  const event = (kind: string, turn: number, text = ""): ServerEvent => ({
    seq: 1,
    at_ms: 1,
    kind,
    actor: "bot",
    client_id: null,
    thread_id: 42,
    turn_id: turn,
    bot_id: 1,
    body: { text, final: text, interrupted: false },
  });
  const say = (transcript: string) =>
    act(() =>
      FakeRecognition.last?.onresult?.({
        resultIndex: 0,
        results: {
          length: 1,
          0: { isFinal: false, length: 1, 0: { transcript } },
        },
      }),
    );

  it("talking over the Bot silences the rest of that answer, not the next one", () => {
    const { spoken } = setupSpeech();
    let emit = (_: ServerEvent) => {};
    vi.spyOn(eventStream, "onServerEvent").mockImplementation((fn) => {
      emit = fn;
      return () => {};
    });
    render(<Harness running={true} />);
    fireEvent.click(screen.getByText("toggle-voice"));
    fireEvent.click(
      screen.getByRole("switch", { name: t("chat.voice.bargeIn") }),
    );
    const tell = (...e: Parameters<typeof event>) =>
      act(() => emit(event(...e)));
    tell("turn.started", 1);
    tell("text.delta", 1, "第一句。");
    say("等等");
    tell("text.delta", 1, "第二句。");
    tell("text.done", 1, "第一句。第二句。");
    tell("turn.ended", 1);
    expect(spoken.map((u) => u.text)).toEqual(["第一句。"]);
    tell("turn.started", 2);
    tell("text.delta", 2, "新的回答。");
    expect(spoken.map((u) => u.text)).toEqual(["第一句。", "新的回答。"]);
  });

  for (const way of [
    [42, null, 43],
    [42, 43],
  ])
    it(`the microphone listens again after going to another conversation (${way.join(" → ")})`, () => {
      setupSpeech();
      vi.spyOn(eventStream, "onServerEvent").mockImplementation(() => () => {});
      const { rerender } = render(<Harness threadId={way[0]} />);
      fireEvent.click(screen.getByText("toggle-voice"));
      const first = FakeRecognition.last;
      expect(first?.started).toBe(1);
      for (const id of way.slice(1)) rerender(<Harness threadId={id} />);
      expect(screen.getByText(t("chat.voice.listening"))).toBeTruthy();
      expect(first?.aborted).toBe(1);
      expect(FakeRecognition.last).not.toBe(first);
      say("你好");
      expect(screen.getByText("你好")).toBeTruthy();
    });
});
