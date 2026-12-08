/** Wording and small helpers for the 連線 card. */
import { getLang, t } from "../../../i18n";

export type Platform = "mac" | "ios" | "android" | "windows";

export function platforms(): { value: Platform; label: string }[] {
  return [
    { value: "mac", label: "Mac" },
    { value: "ios", label: t("system.trust.ios") },
    { value: "android", label: "Android" },
    { value: "windows", label: "Windows" },
  ];
}

/** The tab to open first, from the browser's own description of itself. */
export function guessPlatform(userAgent: string): Platform {
  if (/iPhone|iPad|iPod/.test(userAgent)) return "ios";
  if (/Android/.test(userAgent)) return "android";
  if (/Windows/.test(userAgent)) return "windows";
  return "mac";
}

/** "到 2027年12月2日" / "until Dec 2, 2027"; the date in the browser's own time zone. */
export function expiryText(ms: number): string {
  const d = new Date(ms);
  const date =
    getLang() === "en"
      ? d.toLocaleDateString("en", {
          year: "numeric",
          month: "short",
          day: "numeric",
        })
      : t("system.https.date", {
          y: d.getFullYear(),
          m: d.getMonth() + 1,
          d: d.getDate(),
        });
  return t("system.https.expiry", { date });
}

/** `SHA-256 4F:9A:1C:…:E2:07:B5`: the first and last three bytes. */
export function shortFingerprint(full: string): string {
  const parts = full.split(":");
  if (parts.length <= 6) return `SHA-256 ${full}`;
  return `SHA-256 ${parts.slice(0, 3).join(":")}:…:${parts.slice(-3).join(":")}`;
}

/** The root certificate file this platform downloads. */
export function downloadFor(platform: Platform) {
  return platform === "ios" || platform === "mac"
    ? {
        href: "/anybot-root.mobileconfig",
        kind: "mobileconfig" as const,
        button: t("system.trust.downloadProfile"),
        file: "AnyBot.mobileconfig",
      }
    : {
        href: "/anybot-root.cer",
        kind: "cer" as const,
        button: t("system.trust.downloadRoot"),
        file: t("system.trust.rootFile"),
      };
}

/** One Terminal line that makes this Mac trust the root: it fetches the root from this
 * same address (`-k`: the page may not be trusted yet), stops unless its SHA-256 is
 * `fingerprint`, then trusts it for this user; macOS asks for the password itself. */
export function macCommand(origin: string, fingerprint: string): string {
  const want = fingerprint.toUpperCase();
  return [
    `f=$(mktemp) && curl -fsSLk ${origin}/anybot-root.pem -o "$f"`,
    `[ "$(openssl x509 -in "$f" -noout -fingerprint -sha256 | cut -d= -f2 | tr a-f A-F)" = "${want}" ]`,
    `security add-trusted-cert -r trustRoot -k ~/Library/Keychains/login.keychain-db "$f"`,
    `echo "AnyBot: OK" || echo "AnyBot: failed"`,
  ].join(" && ");
}

/** The steps after the download, one per line. */
export function stepsAfterDownload(platform: Platform): string[] {
  switch (platform) {
    case "mac":
      return [t("system.trust.mac1"), t("system.trust.mac2")];
    case "ios":
      return [t("system.trust.ios1"), t("system.trust.ios2")];
    case "android":
      return [t("system.trust.android1")];
    case "windows":
      return [t("system.trust.windows1")];
  }
}

/** How likely a listed address is the one people use: this page's host first,
 * then home networks, Tailscale, the .local name; container bridges and the rest last. */
function rank(address: string, hostname: string): number {
  const h = address.replace(/^https:\/\//, "").replace(/:\d+$/, "");
  if (h === hostname) return 0;
  if (/^(192\.168\.|10\.)/.test(h)) return 1;
  if (/^100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\./.test(h)) return 2;
  if (h.endsWith(".local")) return 3;
  return 4;
}

/** The listed addresses, the likeliest first. */
export function orderAddresses(
  addresses: string[],
  hostname: string,
): string[] {
  return [...addresses].sort((a, b) => rank(a, hostname) - rank(b, hostname));
}

/** The https address to send people to: the likeliest listed one, else this page's own. */
export function httpsAddress(addresses: string[], host: string): string {
  const hostname = host.replace(/:\d+$/, "");
  return orderAddresses(addresses, hostname)[0] ?? `https://${host}`;
}

/** The same page over https, keeping host, port, path and hash. */
export function httpsVersionOf(loc: {
  host: string;
  pathname: string;
  search: string;
  hash: string;
}): string {
  return `https://${loc.host}${loc.pathname}${loc.search}${loc.hash}`;
}
