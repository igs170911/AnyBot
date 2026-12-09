/**
 * The page of an MCP App's screen as the iframe gets it: a Content-Security-Policy built from what the server
 * declared (never a domain it did not declare), and the iframe's `allow` list.
 */

/** `_meta.ui.csp` of a screen's page. */
export type AppCsp = {
  connectDomains?: string[];
  resourceDomains?: string[];
  frameDomains?: string[];
  baseUriDomains?: string[];
};

/** `_meta.ui.permissions` of a screen's page. */
export type AppPermissions = {
  camera?: object;
  microphone?: object;
  geolocation?: object;
  clipboardWrite?: object;
};

/** The policy when the server declared none (the spec's restrictive default, plus `base-uri 'self'`). */
export const DEFAULT_CSP =
  "default-src 'none'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; " +
  "img-src 'self' data:; media-src 'self' data:; connect-src 'none'; base-uri 'self'";

/** A declared origin, or nothing when it could break out of the policy (quotes, `;`, spaces, keywords). */
function origin(d: unknown): string | null {
  if (typeof d !== "string") return null;
  const s = d.trim();
  if (!s || /[\s;,'"<>]/.test(s)) return null;
  // a scheme with a host (wildcard subdomains allowed): https://x.y, wss://*.x.y:8080
  return /^(https?|wss?):\/\/(\*\.)?[A-Za-z0-9.-]+(:\d+)?(\/\S*)?$/.test(s)
    ? s
    : null;
}

function list(v: unknown): string[] {
  return Array.isArray(v)
    ? v.map(origin).filter((x): x is string => x !== null)
    : [];
}

function join(base: string, extra: string[]): string {
  return [base, ...extra].join(" ");
}

/** The policy for a page: the default when `csp` is not an object, else the spec's construction. */
export function buildCsp(csp: unknown): string {
  if (!csp || typeof csp !== "object") return DEFAULT_CSP;
  const c = csp as AppCsp;
  const res = list(c.resourceDomains);
  const connect = list(c.connectDomains);
  const frames = list(c.frameDomains);
  const bases = list(c.baseUriDomains);
  return [
    "default-src 'none'",
    `script-src ${join("'self' 'unsafe-inline'", res)}`,
    `style-src ${join("'self' 'unsafe-inline'", res)}`,
    `connect-src ${connect.length ? connect.join(" ") : "'none'"}`,
    `img-src ${join("'self' data:", res)}`,
    `font-src ${join("'self'", res)}`,
    `media-src ${join("'self' data:", res)}`,
    `frame-src ${frames.length ? frames.join(" ") : "'none'"}`,
    "object-src 'none'",
    `base-uri ${bases.length ? bases.join(" ") : "'self'"}`,
  ].join("; ");
}

/** The iframe's `allow`: only clipboard-write is granted; camera, microphone and location never are. */
export function buildAllow(permissions: unknown): string | undefined {
  const p = (permissions ?? {}) as AppPermissions;
  return p && typeof p === "object" && p.clipboardWrite
    ? "clipboard-write"
    : undefined;
}

function attr(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/"/g, "&quot;");
}

/**
 * The page with the policy before anything else of it (right after a doctype): the parser puts the `<meta>`
 * into the head, so the policy is in force before the first script, wherever the page's own `<head>` is.
 */
export function withCsp(html: string, policy: string): string {
  const meta = `<meta http-equiv="Content-Security-Policy" content="${attr(policy)}">`;
  const doctype = /^\s*<!doctype[^>]*>/i.exec(html);
  if (doctype) {
    const at = doctype[0].length;
    return html.slice(0, at) + meta + html.slice(at);
  }
  return `<!doctype html>${meta}${html}`;
}
