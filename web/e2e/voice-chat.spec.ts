import { expect, test } from "@playwright/test";
import { answers, fakeService, login, makeBot, SCREENS } from "./helpers";

/** Live voice chat: native speech input, voice fast-turn, streaming TTS, interrupt, and phone layout. */
test("live voice chat sends voice turn, streams spoken sentences, and interrupts cleanly", async ({
  page,
  context,
}) => {
  await page.addInitScript(() => {
    const w = window as unknown as Record<string, unknown>;
    const spoken: string[] = [];
    let cancelled = 0;
    let activeUtterance: { onend?: (() => void) | null } | null = null;
    w.__voiceTest = {
      spoken,
      getCancelled: () => cancelled,
      finishCurrent: () => {
        const u = activeUtterance;
        activeUtterance = null;
        u?.onend?.();
      },
      emitSpeech: (text: string, isFinal: boolean) => {
        const rec = w.__lastRec as
          | {
              onresult?: (e: unknown) => void;
            }
          | undefined;
        rec?.onresult?.({
          resultIndex: 0,
          results: {
            length: 1,
            0: { isFinal, length: 1, 0: { transcript: text } },
          },
        });
      },
    };

    class StubUtterance {
      text: string;
      lang = "";
      rate = 1;
      onend: (() => void) | null = null;
      onerror: (() => void) | null = null;
      constructor(text: string) {
        this.text = text;
      }
    }
    w.SpeechSynthesisUtterance = StubUtterance;
    Object.defineProperty(window, "speechSynthesis", {
      configurable: true,
      value: {
        speak: (u: { text: string; onend?: (() => void) | null }) => {
          spoken.push(u.text);
          activeUtterance = u;
        },
        cancel: () => {
          cancelled += 1;
          activeUtterance = null;
        },
      },
    });

    class StubRecognition {
      continuous = false;
      interimResults = false;
      lang = "";
      onresult: ((e: unknown) => void) | null = null;
      onerror: ((e: unknown) => void) | null = null;
      onend: (() => void) | null = null;
      constructor() {
        w.__lastRec = this;
      }
      start() {}
      stop() {}
      abort() {}
    }
    w.SpeechRecognition = StubRecognition;
  });

  const svc = await fakeService({
    say: "你好！我當然記得你。今天想聊什麼？",
  });
  let botId: number | null = null;
  try {
    await login(context);
    botId = await makeBot(context, "語音甲", [svc]);

    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${botId}`);
    await expect(page.getByLabel("語音聊天")).toBeVisible();

    // Open live voice chat bar
    await page.getByLabel("語音聊天").click();
    const bar = page.getByRole("region", { name: "即時語音聊天" });
    await expect(bar).toBeVisible();
    await expect(bar.getByText("聆聽中")).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/voice-chat-1440.png` });

    // Simulate speaking and click "立刻送出"
    await page.evaluate(() => {
      const vt = (window as unknown as Record<string, unknown>).__voiceTest as {
        emitSpeech: (t: string, f: boolean) => void;
      };
      vt.emitSpeech("你好，記得我嗎", true);
    });
    await expect(bar.getByText("你好，記得我嗎")).toBeVisible();
    await bar.getByRole("button", { name: "立刻送出" }).click();

    // Reply streams in and is queued into speechSynthesis sentence-by-sentence
    await expect(answers(page)).toContainText("你好！我當然記得你。", {
      timeout: 30_000,
    });
    await expect(bar.getByText("說話中")).toBeVisible();
    const firstSpoken = await page.evaluate(() => {
      const vt = (window as unknown as Record<string, unknown>).__voiceTest as {
        spoken: string[];
      };
      return vt.spoken;
    });
    expect(firstSpoken[0]).toBe("你好！");
    await page.screenshot({
      path: `${SCREENS}/voice-chat-speaking-1440.png`,
      animations: "disabled",
    });

    // Interrupt immediately cancels speechSynthesis and returns to Listening
    await bar.getByRole("button", { name: "打斷" }).click();
    await expect(bar.getByText("聆聽中")).toBeVisible();
    const cancelled = await page.evaluate(() => {
      const vt = (window as unknown as Record<string, unknown>).__voiceTest as {
        getCancelled: () => number;
      };
      return vt.getCancelled();
    });
    expect(cancelled).toBeGreaterThan(0);

    // Phone layout check (390x844, no horizontal overflow)
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(bar).toBeVisible();
    const overflow = await page.evaluate(
      () =>
        document.documentElement.scrollWidth >
        document.documentElement.clientWidth,
    );
    expect(overflow).toBe(false);
    await page.screenshot({ path: `${SCREENS}/voice-chat-390.png` });

    // Close voice mode
    await bar.getByLabel("結束語音").click();
    await expect(bar).toHaveCount(0);
  } finally {
    await svc.stop();
    if (botId !== null) {
      await context.request
        .delete(`/api/bots/${botId}?hard=1`)
        .catch(() => undefined);
    }
  }
});
