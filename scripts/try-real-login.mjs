// Log in to the copy that scripts/try-real.sh started, with the password it
// keeps in target/try-real/password (never printed).
//   From a Playwright script:
//     import { tryRealLogin, tryRealUrl } from "../scripts/try-real-login.mjs";
//     await page.goto(tryRealUrl()); await tryRealLogin(page.context());
//   From the command line (checks the login and lists the Bots by name):
//     node scripts/try-real-login.mjs
import { readFileSync } from "node:fs";
import path from "node:path";

const dir = path.resolve(import.meta.dirname, "..", "target", "try-real");
const read = (name) => readFileSync(path.join(dir, name), "utf8").trim();

/** The copy's address, e.g. http://127.0.0.1:7790. */
export const tryRealUrl = () => read("url");

/** Log a Playwright BrowserContext in (it keeps the session cookie). */
export async function tryRealLogin(context) {
  const res = await context.request.post(`${tryRealUrl()}/api/auth/login`, {
    data: { password: read("password") },
  });
  if (!res.ok()) throw new Error(`try-real login failed: HTTP ${res.status()}`);
}

/** Log in with fetch; the cookie header to send with later requests. */
export async function tryRealCookie() {
  const res = await fetch(`${tryRealUrl()}/api/auth/login`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ password: read("password") }),
  });
  if (!res.ok) throw new Error(`try-real login failed: HTTP ${res.status}`);
  return res.headers
    .getSetCookie()
    .map((c) => c.split(";")[0])
    .join("; ");
}

async function main() {
  const cookie = await tryRealCookie();
  console.log(`try-real: logged in to ${tryRealUrl()}`);
  const res = await fetch(`${tryRealUrl()}/api/bots`, { headers: { cookie } });
  if (!res.ok) throw new Error(`try-real: GET /api/bots: HTTP ${res.status}`);
  const body = await res.json();
  const bots = Array.isArray(body) ? body : (body.bots ?? body.items ?? []);
  console.log(`try-real: ${bots.length} Bot(s): ${bots.map((b) => b.name).join(", ")}`);
}

if (process.argv[1] === import.meta.filename) {
  main().catch((e) => {
    console.error(e.message);
    process.exit(1);
  });
}
