/** A small MCP App page for `#/design`: it does the handshake and shows the result it is given. */
import type { McpAppPage } from "../../lib/api/mcpApp";
import type { McpAppCall } from "./McpAppFrame";

const HTML = `<!doctype html><html><head><style>
body{margin:0;padding:1em;font-family:var(--font-sans);color:var(--color-text-primary);font-size:var(--font-text-md-size)}
b{font-size:var(--font-heading-lg-size);font-weight:var(--font-weight-semibold)}
</style></head><body><b id="v">…</b><div id="s"></div><script>
var n=1;function req(m,p){parent.postMessage({jsonrpc:"2.0",id:n++,method:m,params:p},"*")}
addEventListener("message",function(e){var m=e.data||{};
if(m.id===1&&m.result){var v=m.result.hostContext.styles.variables;for(var k in v)document.documentElement.style.setProperty(k,v[k]);
parent.postMessage({jsonrpc:"2.0",method:"ui/notifications/initialized",params:{}},"*");
parent.postMessage({jsonrpc:"2.0",method:"ui/notifications/size-changed",params:{height:document.body.scrollHeight}},"*")}
if(m.method==="ui/notifications/tool-result")document.getElementById("v").textContent=m.params.structuredContent.label;
if(m.method==="ui/notifications/tool-input")document.getElementById("s").textContent=JSON.stringify(m.params.arguments)});
req("ui/initialize",{appInfo:{name:"sample",version:"1"},appCapabilities:{},protocolVersion:"2026-01-26"});
</script></body></html>`;

/** The sample page, as if a server had given it. */
export const SAMPLE_PAGE: McpAppPage = {
  html: HTML,
  csp: null,
  permissions: null,
  prefers_border: true,
  tool: { name: "show_sample" },
};

/** A call of the sample tool whose result says `label`. */
export function sampleCall(label: string): McpAppCall {
  return {
    server_id: 0,
    server: "sample",
    tool: "show_sample",
    resource_uri: "ui://sample/app.html",
    args: { n: 1 },
    result: { content: [], structuredContent: { label } },
  };
}
