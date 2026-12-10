/** AnyBot's theme as the CSS variables an MCP App's screen understands (`hostContext.styles.variables`). */

/** Spec variable ← the theme token whose computed value it gets (or a fixed value). */
const MAP: Record<string, string> = {
  "--color-background-primary": "var:--card",
  "--color-background-secondary": "var:--paper",
  "--color-background-tertiary": "var:--raise",
  "--color-background-inverse": "var:--ink",
  "--color-background-info": "var:--st-running-bg",
  "--color-background-danger": "var:--st-error-bg",
  "--color-background-success": "var:--st-ok-bg",
  "--color-background-warning": "var:--st-wait-bg",
  "--color-background-disabled": "var:--raise",
  "--color-text-primary": "var:--ink",
  "--color-text-secondary": "var:--sub",
  "--color-text-tertiary": "var:--sub",
  "--color-text-inverse": "var:--card",
  "--color-text-info": "var:--st-running",
  "--color-text-danger": "var:--st-error",
  "--color-text-success": "var:--st-ok",
  "--color-text-warning": "var:--st-wait",
  "--color-text-disabled": "var:--sub",
  "--color-border-primary": "var:--line",
  "--color-border-secondary": "var:--line",
  "--color-border-tertiary": "var:--line",
  "--color-border-inverse": "var:--ink",
  "--color-border-info": "var:--st-running",
  "--color-border-danger": "var:--st-error",
  "--color-border-success": "var:--st-ok",
  "--color-border-warning": "var:--st-wait",
  "--color-border-disabled": "var:--line",
  "--color-ring-primary": "var:--acc",
  "--color-ring-info": "var:--st-running",
  "--color-ring-danger": "var:--st-error",
  "--color-ring-success": "var:--st-ok",
  "--color-ring-warning": "var:--st-wait",
  "--font-sans": "var:--font-ui",
  "--font-mono": "var:--mono",
  "--font-weight-normal": "400",
  "--font-weight-medium": "600",
  "--font-weight-semibold": "600",
  "--font-weight-bold": "600",
  "--font-text-xs-size": "var:--fs-caption",
  "--font-text-sm-size": "var:--fs-caption",
  "--font-text-md-size": "var:--fs-body",
  "--font-text-lg-size": "var:--fs-section",
  "--font-heading-xs-size": "var:--fs-body",
  "--font-heading-sm-size": "var:--fs-section",
  "--font-heading-md-size": "var:--fs-section",
  "--font-heading-lg-size": "var:--fs-page",
  "--font-heading-xl-size": "var:--fs-page",
  "--border-radius-xs": "var:--r1",
  "--border-radius-sm": "var:--r1",
  "--border-radius-md": "var:--r2",
  "--border-radius-lg": "var:--r3",
  "--border-radius-xl": "var:--r3",
  "--border-radius-full": "var:--rpill",
  "--border-width-regular": "1px",
};

/** The spec's variables with the current values of the theme (a token the theme lacks is left out). */
export function appStyles(
  root: HTMLElement = document.documentElement,
): Record<string, string> {
  const style = getComputedStyle(root);
  const out: Record<string, string> = {};
  for (const [name, from] of Object.entries(MAP)) {
    const v = from.startsWith("var:")
      ? style.getPropertyValue(from.slice(4)).trim()
      : from;
    // a value cannot close the declaration it is put in
    if (v) out[name] = v.replace(/[<>{};]/g, "");
  }
  return out;
}
