import type {
  FullConfig,
  FullResult,
  Reporter,
  Suite,
  TestCase,
} from "@playwright/test/reporter";
import { PASSWORD } from "./helpers";

/**
 * Every spec shares one server and one data folder, so a spec that changes a
 * shared thing (the defaults every Bot inherits, the rule template new Bots
 * copy, system settings, secrets, skills) and does not put it back breaks whichever
 * spec runs later. After the last test of each spec file this reporter reads
 * that shared state and compares it with the state after the previous file;
 * a difference is printed with the file that caused it and fails the run.
 * Put the thing back in an `afterAll`, or use a Bot the spec creates itself.
 */

const SYSTEM_KEYS = [
  "browser.open_wait_s",
  "browser.max_tabs",
  "browser.close_when_done",
  "browser.confirm_s",
  "browser.post_keep_days",
  "server.port",
  "server.bind",
  "server.https",
  "gate.ask_timeout_min",
  "files.env_strip",
  "files.max_mb",
];

type Snapshot = Record<string, unknown>;

class Client {
  private cookie = "";
  constructor(private readonly base: string) {}

  private async raw(path: string, init: RequestInit = {}) {
    return fetch(this.base + path, {
      ...init,
      headers: {
        "content-type": "application/json",
        ...(this.cookie ? { cookie: this.cookie } : {}),
      },
    });
  }

  async get(path: string): Promise<unknown | null> {
    let res = await this.raw(path);
    if (res.status === 401 && (await this.login())) res = await this.raw(path);
    return res.ok ? res.json() : null;
  }

  /** Logs in only when a password exists, so a first-run server is left alone. */
  private async login(): Promise<boolean> {
    const state = await fetch(`${this.base}/api/auth/state`);
    const body = (await state.json()) as { password_set?: boolean };
    if (!body.password_set) return false;
    this.cookie = "";
    const res = await this.raw("/api/auth/login", {
      method: "POST",
      body: JSON.stringify({ password: PASSWORD }),
    });
    const set = res.headers.getSetCookie().map((c) => c.split(";")[0]);
    this.cookie = set.join("; ");
    return res.ok;
  }
}

async function snapshot(api: Client): Promise<Snapshot | null> {
  const out: Snapshot = {};
  const defaults = (await api.get("/api/settings?bot=default")) as {
    settings: Record<string, { value: unknown }>;
  } | null;
  if (!defaults) return null;
  for (const [key, v] of Object.entries(defaults.settings)) {
    out[`default ${key}`] = v.value;
  }
  for (const key of SYSTEM_KEYS) {
    const r = (await api.get(`/api/settings/${key}`)) as {
      value: unknown;
    } | null;
    out[`system ${key}`] = r?.value;
  }
  const secrets = (await api.get("/api/secrets")) as {
    secrets?: { id: number; kind: string }[];
  } | null;
  // the server makes its own service keys (push-vapid) on first use
  out.secrets = (secrets?.secrets ?? [])
    .filter((s) => s.kind !== "service_key")
    .map((s) => s.id)
    .join(",");
  const skills = (await api.get("/api/skills")) as {
    skills?: { id: string | number; enabled?: boolean }[];
  } | null;
  out.skills = (skills?.skills ?? [])
    .map((s) => `${s.id}:${s.enabled ?? ""}`)
    .join(",");
  // the rule template (bot 0) every new Bot copies; hit counts are not state
  const rules = (await api.get("/api/gate/rules?bot=0")) as {
    rules?: Record<string, unknown>[];
  } | null;
  out["template rules"] = (rules?.rules ?? [])
    .map((r) =>
      [
        r.id,
        r.category,
        r.action,
        r.target,
        r.result,
        r.phase,
        r.how,
        r.enabled,
        r.status,
        r.version,
      ].join(":"),
    )
    .join(",");
  return out;
}

export default class StateGuard implements Reporter {
  private api: Client | null = null;
  private lastOfFile = new Set<TestCase>();
  private last: Snapshot | null = null;
  private leaks: string[] = [];
  private pending: Promise<void> = Promise.resolve();

  onBegin(_config: FullConfig, suite: Suite) {
    const base = process.env.E2E_URL;
    if (base) this.api = new Client(base);
    const seen = new Map<string, TestCase>();
    for (const t of suite.allTests()) seen.set(t.location.file, t);
    this.lastOfFile = new Set(seen.values());
  }

  onTestEnd(test: TestCase) {
    if (!this.api || !this.lastOfFile.has(test)) return;
    const file = test.location.file.replace(/^.*\/e2e\//, "");
    const api = this.api;
    this.pending = this.pending.then(async () => {
      const now = await snapshot(api).catch(() => null);
      if (!now) return;
      if (this.last) {
        for (const key of Object.keys(now)) {
          if (JSON.stringify(now[key]) !== JSON.stringify(this.last[key])) {
            this.leaks.push(
              `${file} changed ${key}: ${JSON.stringify(this.last[key])} -> ${JSON.stringify(now[key])}`,
            );
          }
        }
      }
      this.last = now;
    });
  }

  async onEnd(): Promise<{ status: FullResult["status"] } | undefined> {
    await this.pending;
    if (this.leaks.length === 0) return undefined;
    console.error(
      `\nShared e2e state was left changed (put it back in afterAll):\n  ${this.leaks.join("\n  ")}\n`,
    );
    return { status: "failed" };
  }
}
