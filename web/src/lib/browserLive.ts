import { t } from "../i18n";
import { reasonOf, toast } from "../ui/toastStore";
import { request } from "./request";

export type LiveState = {
  live: boolean;
  url?: string;
  title?: string;
  /** The person is driving the tab. */
  taken?: boolean;
  /** The tab's profile is open in the person's own window on this computer (#550). */
  own_window?: boolean;
  /** Why the address the person typed last was not opened (`@i18n:…`), until they steer again. */
  refused?: string | null;
  /** Every tab of the conversation, the one shown marked. */
  tabs?: LiveTab[];
};

export type LiveTab = {
  id: string;
  title: string;
  url: string;
  current: boolean;
};

/** The live view's socket of a thread's browser tab (the screencast runs only while it is open). */
export const browserLivePath = (threadId: number) =>
  `/api/threads/${threadId}/browser/live`;

/** `/api/threads/{id}/browser/taken`: take the tab over, or hand it back. */
export const browserLiveApi = {
  take: (thread: number, taken: boolean) =>
    request<{ taken: boolean }>("PUT", `/threads/${thread}/browser/taken`, {
      taken,
    }),
};

/**
 * 「在我的電腦上開這頁，我自己登入」 (#550): the Bot's page opens in an ordinary browser window on this
 * computer with the Bot's profile; closing it gives it back, and a question card waiting for the person
 * is answered with 「我在自己的視窗登入好了」 so the Bot goes on by itself. A failure is toasted.
 */
export async function openOwnWindow(thread: number, fromCard: boolean) {
  const answer = fromCard ? t("threads.live.ownWindowDone") : undefined;
  try {
    await request<{ ok: boolean }>(
      "POST",
      `/threads/${thread}/browser/own-window`,
      { answer },
    );
  } catch (err) {
    toast.failed(reasonOf(err));
  }
}
