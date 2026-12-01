/** Thin typed helpers over fetch; the session cookie is same-origin. */

export class ApiError extends Error {
  readonly status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

async function request<T>(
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
        body === undefined ? undefined : { "Content-Type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new ApiError(0, "連不上伺服器");
  }
  const data: unknown = await res.json().catch(() => null);
  if (!res.ok) {
    const msg =
      typeof data === "object" && data !== null && "error" in data
        ? String((data as { error: unknown }).error)
        : `錯誤 ${res.status}`;
    throw new ApiError(res.status, msg);
  }
  return data as T;
}

export type AuthState = { password_set: boolean; logged_in: boolean };
export type SettingValue = { value: unknown; source: string };

export type ServerEvent = {
  seq: number;
  at_ms: number;
  kind: string;
  actor: string;
  body: unknown;
  client_id: string | null;
};

export const api = {
  authState: () => request<AuthState>("GET", "/auth/state"),
  setup: (password: string) =>
    request<{ device_id: string }>("POST", "/auth/setup", { password }),
  login: (password: string) =>
    request<{ device_id: string }>("POST", "/auth/login", { password }),
  logout: () => request<{ ok: boolean }>("POST", "/auth/logout"),
  getSetting: (key: string) =>
    request<SettingValue>("GET", `/settings/${encodeURIComponent(key)}`),
  putSetting: (key: string, value: unknown) =>
    request<SettingValue>("PUT", `/settings/${encodeURIComponent(key)}`, {
      value,
    }),
  testEvent: (clientId: string, text: string) =>
    request<{ seq: number }>("POST", "/test-event", {
      client_id: clientId,
      text,
    }),
};
