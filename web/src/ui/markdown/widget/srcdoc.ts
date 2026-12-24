import { t } from "../../../i18n";
import type { Words } from "./kit/base";
/** The page a widget runs in: its CSP, the app theme as CSS variables, the bridge script and the kit. */
import { KIT_CSS, KIT_SCRIPT } from "./kit/kit";

/** Theme tokens a widget can use as `var(--name)`. */
export const THEME_VARS = [
  "--ink",
  "--sub",
  "--paper",
  "--card",
  "--raise",
  "--line",
  "--acc",
  "--acc-soft",
  "--blue",
  "--ok",
  "--bad",
  "--amber",
  "--amberbg",
  "--purple",
  "--st-ok",
  "--st-ok-bg",
  "--st-error",
  "--st-error-bg",
  "--st-running",
  "--st-running-bg",
  "--st-wait",
  "--st-wait-bg",
  "--r1",
  "--r2",
  "--r3",
  "--s1",
  "--s2",
  "--s3",
  "--s4",
  "--fs-body",
  "--fs-caption",
  "--fs-section",
  "--fs-answer",
  "--font-ui",
  "--font-answer",
  "--mono",
];

export const CSP =
  "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; font-src data:";

export const MESSAGE_TYPE = "anybot-widget";
export const THEME_TYPE = "anybot-theme";

export type Vars = Record<string, string>;

/** The current computed values of the theme tokens. */
export function readVars(root: HTMLElement = document.documentElement) {
  const style = getComputedStyle(root);
  const vars: Vars = {};
  // an iframe whose colour scheme differs from the page paints an opaque white canvas
  vars["color-scheme"] = style.colorScheme || "light";
  for (const name of THEME_VARS) {
    const v = style.getPropertyValue(name).trim();
    if (v) vars[name] = v;
  }
  return vars;
}

function declarations(vars: Vars): string {
  return Object.entries(vars)
    .map(([k, v]) => `${k}:${v.replace(/[<>{};]/g, "")}`)
    .join(";");
}

const BASE_CSS =
  "html,body{margin:0;padding:0;background:transparent}" +
  "body{display:flow-root;color:var(--ink);font-family:var(--font-ui,sans-serif);font-size:var(--fs-body,14px);line-height:1.6}" +
  "*{box-sizing:border-box}button{font:inherit}";

const BRIDGE = `(function(){
var T=${JSON.stringify(MESSAGE_TYPE)};
// only right after the person clicked or typed in the widget: a widget cannot speak for them on its own
window.anybot={send:function(text){var u=navigator.userActivation;if(u&&!u.isActive)return;parent.postMessage({type:T,kind:"send",text:String(text)},"*")}};
function report(){parent.postMessage({type:T,kind:"height",h:Math.ceil(document.body.getBoundingClientRect().height)},"*")}
document.addEventListener("DOMContentLoaded",function(){
new ResizeObserver(report).observe(document.body);report();
});
window.addEventListener("message",function(e){
if(e.source!==parent||!e.data||e.data.type!==${JSON.stringify(THEME_TYPE)})return;
var v=e.data.vars||{};for(var k in v)document.documentElement.style.setProperty(k,v[k]);
});
})();`;

/** The whole document for the iframe's `srcdoc`. */
export function buildSrcdoc(html: string, vars: Vars, bare = false): string {
  const words: Words = {
    prev: t("ui.md.prev"),
    next: t("ui.md.next"),
    submit: t("ui.md.widgetSubmit"),
    reset: t("ui.md.widgetReset"),
    filter: t("ui.md.widgetFilter"),
    invalid: t("ui.md.widgetInvalid"),
    all: t("ui.md.widgetAll"),
    less: t("ui.md.widgetLess"),
    more: t("ui.md.widgetMore"),
    retry: t("ui.md.widgetRetry"),
  };
  return (
    `<!doctype html><html><head><meta charset="utf-8">` +
    `<meta http-equiv="Content-Security-Policy" content="${CSP}">` +
    `<style>:root{${declarations(vars)}}${BASE_CSS}${KIT_CSS}</style>` +
    `<script>${BRIDGE}\nwindow.abWords=${JSON.stringify(words).replaceAll("<", "\\u003c")};\n${KIT_SCRIPT}</script></head><body${bare ? ' class="bare"' : ""}>${html}</body></html>`
  );
}
