import { describe, expect, it } from "vitest";
import {
  downloadFor,
  expiryText,
  guessPlatform,
  httpsAddress,
  httpsVersionOf,
  macCommand,
  orderAddresses,
  shortFingerprint,
} from "./https";

describe("https helpers", () => {
  it("guesses_the_tab_from_the_browser", () => {
    expect(guessPlatform("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0)")).toBe(
      "ios",
    );
    expect(guessPlatform("Mozilla/5.0 (Linux; Android 14)")).toBe("android");
    expect(guessPlatform("Mozilla/5.0 (Windows NT 10.0)")).toBe("windows");
    expect(guessPlatform("Mozilla/5.0 (Macintosh)")).toBe("mac");
  });

  it("writes_the_expiry_date_in_chinese", () => {
    expect(expiryText(new Date(2027, 11, 2, 12).getTime())).toBe(
      "到 2027年12月2日",
    );
  });

  it("shortens_the_fingerprint_to_three_bytes_at_each_end", () => {
    const full = Array.from({ length: 32 }, (_, i) =>
      i.toString(16).padStart(2, "0").toUpperCase(),
    ).join(":");
    expect(shortFingerprint(full)).toBe("SHA-256 00:01:02:…:1D:1E:1F");
  });

  it("iphone_and_mac_download_the_profile_others_the_certificate", () => {
    for (const p of ["ios", "mac"] as const) {
      expect(downloadFor(p).href).toBe("/anybot-root.mobileconfig");
      expect(downloadFor(p).kind).toBe("mobileconfig");
    }
    for (const p of ["android", "windows"] as const) {
      expect(downloadFor(p).href).toBe("/anybot-root.cer");
    }
  });

  it("the_mac_line_checks_the_fingerprint_before_trusting", () => {
    const line = macCommand("http://10.0.0.25:7700", "ab:cd");
    expect(line).toContain("curl -fsSLk http://10.0.0.25:7700/anybot-root.pem");
    expect(line).toContain('= "AB:CD" ]');
    // the trust step comes only after the check
    expect(line.indexOf('"AB:CD"')).toBeLessThan(
      line.indexOf("add-trusted-cert"),
    );
    expect(line).toContain("login.keychain-db");
  });

  it("builds_the_https_version_of_this_page", () => {
    expect(
      httpsVersionOf({
        host: "10.0.0.25:7700",
        pathname: "/",
        search: "",
        hash: "#/manage/system",
      }),
    ).toBe("https://10.0.0.25:7700/#/manage/system");
    expect(httpsAddress([], "a:1")).toBe("https://a:1");
    expect(httpsAddress(["https://x:1"], "a:1")).toBe("https://x:1");
  });
});

describe("orderAddresses", () => {
  it("puts_this_page_then_home_network_first_and_bridges_last", () => {
    const got = orderAddresses(
      [
        "https://172.17.0.1:7700",
        "https://ai.local:7700",
        "https://100.64.0.6:7700",
        "https://10.0.0.25:7700",
      ],
      "100.64.0.6",
    );
    expect(got).toEqual([
      "https://100.64.0.6:7700",
      "https://10.0.0.25:7700",
      "https://ai.local:7700",
      "https://172.17.0.1:7700",
    ]);
  });
});
