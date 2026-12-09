import { describe, expect, it } from "vitest";
import { buildAllow, buildCsp, DEFAULT_CSP, withCsp } from "./csp";
import { appStyles } from "./styles";

describe("buildCsp", () => {
  it("uses_the_restrictive_default_when_nothing_is_declared", () => {
    expect(buildCsp(null)).toBe(DEFAULT_CSP);
    expect(buildCsp(undefined)).toBe(DEFAULT_CSP);
    expect(DEFAULT_CSP).toContain("default-src 'none'");
    expect(DEFAULT_CSP).toContain("connect-src 'none'");
    expect(DEFAULT_CSP).toContain("img-src 'self' data:");
  });

  it("adds_only_the_declared_domains_to_their_directives", () => {
    const p = buildCsp({
      connectDomains: ["https://api.example.com", "wss://live.example.com"],
      resourceDomains: ["https://*.cdn.example.com"],
      frameDomains: ["https://www.youtube.com"],
      baseUriDomains: ["https://base.example.com"],
    });
    expect(p).toContain(
      "connect-src https://api.example.com wss://live.example.com",
    );
    expect(p).toContain(
      "script-src 'self' 'unsafe-inline' https://*.cdn.example.com",
    );
    expect(p).toContain("img-src 'self' data: https://*.cdn.example.com");
    expect(p).toContain("font-src 'self' https://*.cdn.example.com");
    expect(p).toContain("frame-src https://www.youtube.com");
    expect(p).toContain("object-src 'none'");
    expect(p).toContain("base-uri https://base.example.com");
  });

  it("closes_what_was_not_declared_and_drops_values_that_could_break_out", () => {
    const p = buildCsp({
      connectDomains: [
        "https://ok.example.com",
        "https://x.example.com; script-src *",
        "*",
        "'self'",
        5,
      ],
    });
    expect(p).toContain("connect-src https://ok.example.com");
    expect(p).not.toContain("script-src *");
    expect(p).not.toContain(" * ");
    expect(p).toContain("frame-src 'none'");
    expect(p).toContain("base-uri 'self'");
    expect(buildCsp({ connectDomains: ["javascript:x"] })).toContain(
      "connect-src 'none'",
    );
  });
});

describe("page", () => {
  it("puts_the_policy_before_the_page_and_grants_only_clipboard_write", () => {
    const doc = withCsp(
      "<!DOCTYPE html><html><head><script>1</script></head></html>",
      "default-src 'none'",
    );
    expect(doc.indexOf("Content-Security-Policy")).toBeLessThan(
      doc.indexOf("<script>"),
    );
    expect(doc.startsWith("<!DOCTYPE html><meta")).toBe(true);
    expect(withCsp("<p>x</p>", 'a "b"')).toContain('content="a &quot;b&quot;"');
    expect(buildAllow({ clipboardWrite: {}, camera: {} })).toBe(
      "clipboard-write",
    );
    expect(buildAllow({ camera: {}, microphone: {}, geolocation: {} })).toBe(
      undefined,
    );
    expect(buildAllow(null)).toBe(undefined);
  });

  it("maps_the_theme_onto_the_spec_variables", () => {
    document.documentElement.style.setProperty("--ink", "#101010");
    document.documentElement.style.setProperty("--fs-body", "14px");
    const v = appStyles();
    expect(v["--color-text-primary"]).toBe("#101010");
    expect(v["--font-text-md-size"]).toBe("14px");
    expect(v["--font-weight-semibold"]).toBe("600");
    expect(v["--color-ring-primary"]).toBeUndefined();
    document.documentElement.style.removeProperty("--ink");
    document.documentElement.style.removeProperty("--fs-body");
  });
});
