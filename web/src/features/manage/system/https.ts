/** Wording and small helpers for the 連線 card. */

export type Platform = "mac" | "ios" | "android" | "windows";

export const PLATFORMS: { value: Platform; label: string }[] = [
  { value: "mac", label: "Mac" },
  { value: "ios", label: "iPhone／iPad" },
  { value: "android", label: "Android" },
  { value: "windows", label: "Windows" },
];

/** The tab to open first, from the browser's own description of itself. */
export function guessPlatform(userAgent: string): Platform {
  if (/iPhone|iPad|iPod/.test(userAgent)) return "ios";
  if (/Android/.test(userAgent)) return "android";
  if (/Windows/.test(userAgent)) return "windows";
  return "mac";
}

/** "到 2027年12月2日"; the date as the browser's own time zone sees it. */
export function expiryText(ms: number): string {
  const d = new Date(ms);
  return `到 ${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日`;
}

/** `SHA-256 4F:9A:1C:…:E2:07:B5`: the first and last three bytes. */
export function shortFingerprint(full: string): string {
  const parts = full.split(":");
  if (parts.length <= 6) return `SHA-256 ${full}`;
  return `SHA-256 ${parts.slice(0, 3).join(":")}:…:${parts.slice(-3).join(":")}`;
}

/** The root certificate file this platform downloads. */
export function downloadFor(platform: Platform) {
  return platform === "ios"
    ? {
        href: "/anybot-root.mobileconfig",
        kind: "mobileconfig" as const,
        button: "下載描述檔",
        file: "AnyBot.mobileconfig",
      }
    : {
        href: "/anybot-root.cer",
        kind: "cer" as const,
        button: "下載根憑證",
        file: "AnyBot-根憑證.cer",
      };
}

/** The steps after the download, one per line. */
export function stepsAfterDownload(platform: Platform): string[] {
  switch (platform) {
    case "mac":
      return [
        "打開下載的檔案，加入「鑰匙圈存取」的「系統」",
        "在鑰匙圈雙擊「AnyBot 根憑證」› 信任 › 選「永遠信任」",
      ];
    case "ios":
      return [
        "設定 › 已下載描述檔 › 安裝",
        "設定 › 一般 › 關於本機 › 憑證信任設定 › 打開 AnyBot 根憑證的完整信任",
      ];
    case "android":
      return ["設定 › 安全性 › 安裝憑證 › CA 憑證，選剛下載的檔案"];
    case "windows":
      return ["打開檔案 › 安裝憑證，放進「受信任的根憑證授權單位」"];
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
