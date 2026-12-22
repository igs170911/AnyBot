import { errorText } from "../apiError";
import { splitSse } from "../postStream";
import { ApiError } from "../request";

/** One event of a model answer, as the server streams it. */
export type ModelEvent =
  | { type: "text_delta" | "thinking_delta"; text: string }
  | { type: "tool_call"; id: string; name: string; args_json: string }
  | { type: "usage"; input: number; output: number }
  | { type: "done"; reason: string }
  | { type: "error"; kind: string; message: string };

/** POST a question to `/api<path>`; `onEvent` is called as each event of the answer arrives. */
export async function postModel(
  path: string,
  body: unknown,
  onEvent: (e: ModelEvent) => void,
  signal?: AbortSignal,
): Promise<void> {
  const res = await fetch(`/api${path}`, {
    method: "POST",
    credentials: "same-origin",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
    signal,
  });
  if (!res.ok || !res.body) {
    const data: unknown = await res.json().catch(() => null);
    throw new ApiError(res.status, errorText(res.status, data));
  }
  const reader = res.body.getReader();
  const decoder = new TextDecoder();
  let rest = "";
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    const parsed = splitSse(rest + decoder.decode(value, { stream: true }));
    rest = parsed.rest;
    for (const d of parsed.data) onEvent(JSON.parse(d) as ModelEvent);
  }
}
