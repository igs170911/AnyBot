import { errorText, offlineText } from "./apiError";

/** Thin typed helpers over fetch; the session cookie is same-origin. */

export class ApiError extends Error {
  readonly status: number;
  /** The server's error code, when it gave one. */
  readonly code: string | undefined;
  constructor(status: number, message: string, code?: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

/** The `code` of an error answer, if any. */
function codeOf(data: unknown): string | undefined {
  const c = (data as { code?: unknown } | null)?.code;
  return typeof c === "string" ? c : undefined;
}

export async function request<T>(
  method: string,
  path: string,
  body?: unknown,
): Promise<T> {
  let res: Response;
  try {
    res = await fetch(`/api${path}`, {
      method,
      credentials: "same-origin",
      headers:
        body === undefined
          ? undefined
          : {
              "Content-Type":
                body instanceof Blob ? body.type : "application/json",
            },
      body:
        body === undefined || body instanceof Blob
          ? body
          : JSON.stringify(body),
    });
  } catch {
    throw new ApiError(0, offlineText());
  }
  const data: unknown = await res.json().catch(() => null);
  if (!res.ok) {
    throw new ApiError(res.status, errorText(res.status, data), codeOf(data));
  }
  return data as T;
}
