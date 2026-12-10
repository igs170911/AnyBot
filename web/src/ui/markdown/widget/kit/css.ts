/**
 * The widget page's styles: plain HTML (headings, tables, buttons, inputs) looks like AnyBot without any
 * styling of its own, and the kit's `ab-` parts are laid out. Only theme variables, so light and dark follow.
 */

const PLAIN =
  "body{padding:var(--s2)}" +
  "h1,h2,h3{margin:var(--s2) 0 var(--s1);font-weight:600;line-height:1.3}" +
  "h1{font-size:var(--fs-section)}h2,h3{font-size:var(--fs-body)}" +
  "p{margin:0 0 var(--s1)}a{color:var(--blue)}" +
  "table{border-collapse:collapse;width:100%;margin:var(--s1) 0}" +
  "th,td{border-bottom:1px solid var(--line);padding:var(--s1);text-align:left;vertical-align:top}" +
  "th{color:var(--sub);font-weight:600;font-size:var(--fs-caption)}" +
  "button{cursor:pointer;padding:var(--s1) var(--s2);border:1px solid var(--line);border-radius:var(--r1);" +
  "background:var(--card);color:var(--ink)}button:hover{border-color:var(--acc)}" +
  "button.primary{background:var(--acc);border-color:var(--acc);color:var(--paper)}" +
  "input,select,textarea{font:inherit;color:var(--ink);background:var(--card);border:1px solid var(--line);" +
  "border-radius:var(--r1);padding:var(--s1)}" +
  "code{font-family:var(--mono);font-size:var(--fs-caption)}";

const PARTS =
  "ab-card,ab-choice{display:block;background:var(--card);border:1px solid var(--line);border-radius:var(--r2);" +
  "padding:var(--s2);margin:0 0 var(--s1)}" +
  "ab-card[tone=ok]{border-left:2px solid var(--st-ok)}ab-card[tone=bad]{border-left:2px solid var(--st-error)}" +
  "ab-card[tone=wait]{border-left:2px solid var(--st-wait)}ab-card[tone=acc]{border-left:2px solid var(--acc)}" +
  ".ab-card-title{font-weight:600;margin:0 0 var(--s1)}" +
  "ab-choice{cursor:pointer}ab-choice:hover,ab-choice:focus-visible{border-color:var(--acc);outline:none}" +
  "ab-choice[data-picked]{border-color:var(--acc);background:var(--acc-soft)}" +
  "ab-grid{display:grid;gap:var(--s1);margin:0 0 var(--s1);grid-template-columns:repeat(var(--ab-cols,3),minmax(0,1fr))}" +
  "@media (max-width:480px){ab-grid{grid-template-columns:minmax(0,1fr)}}" +
  "ab-grid>*{margin:0}" +
  "ab-stat{display:block;background:var(--card);border:1px solid var(--line);border-radius:var(--r2);padding:var(--s2)}" +
  ".ab-stat-label{color:var(--sub);font-size:var(--fs-caption)}" +
  ".ab-stat-value{font-size:var(--fs-section);font-weight:600;line-height:1.3}" +
  ".ab-stat-delta{font-size:var(--fs-caption)}.ab-stat-delta[data-tone=ok]{color:var(--st-ok)}" +
  ".ab-stat-delta[data-tone=bad]{color:var(--st-error)}" +
  "ab-badge{display:inline-block;padding:0 var(--s1);border-radius:var(--r1);font-size:var(--fs-caption);" +
  "background:var(--raise);color:var(--sub)}" +
  "ab-badge[tone=ok]{background:var(--st-ok-bg);color:var(--st-ok)}" +
  "ab-badge[tone=bad]{background:var(--st-error-bg);color:var(--st-error)}" +
  "ab-badge[tone=wait]{background:var(--st-wait-bg);color:var(--st-wait)}" +
  "ab-badge[tone=acc]{background:var(--acc-soft);color:var(--acc)}" +
  "ab-progress{display:block;margin:0 0 var(--s1)}" +
  ".ab-progress-head{display:flex;justify-content:space-between;font-size:var(--fs-caption);color:var(--sub)}" +
  ".ab-progress-track{height:var(--s1);background:var(--raise);border-radius:var(--r1);overflow:hidden}" +
  ".ab-progress-fill{height:100%;background:var(--acc)}" +
  "ab-steps{display:block;padding:0;margin:0 0 var(--s1);list-style:none}" +
  "ab-steps>li{position:relative;padding:0 0 var(--s1) var(--s3);list-style:none}" +
  "ab-steps>li::before{content:'';position:absolute;left:0;top:var(--s1);width:var(--s1);height:var(--s1);" +
  "border-radius:50%;border:1px solid var(--sub)}" +
  "ab-steps>li[done]{color:var(--sub)}ab-steps>li[done]::before{background:var(--st-ok);border-color:var(--st-ok)}" +
  "ab-steps>li[now]{font-weight:600}ab-steps>li[now]::before{border-color:var(--acc);background:var(--acc-soft)}" +
  "ab-tabs{display:block}.ab-tabs-bar{display:flex;gap:var(--s1);margin:0 0 var(--s1);flex-wrap:wrap}" +
  ".ab-tabs-bar>button[aria-selected=true]{border-color:var(--acc);background:var(--acc-soft)}" +
  "ab-chart{display:block;margin:0 0 var(--s1);background:var(--card);border:1px solid var(--line);" +
  "border-radius:var(--r2);padding:var(--s2)}ab-chart svg{width:100%;height:auto;display:block}" +
  ".ab-chart-text{fill:var(--sub);font-size:var(--fs-caption);font-family:var(--font-ui)}" +
  ".ab-chart-grid{stroke:var(--line);stroke-width:1}" +
  ".ab-chart-line{fill:none;stroke-width:2}.ab-chart-hole{fill:var(--card)}" +
  ".ab-chart-legend{display:flex;gap:var(--s2);flex-wrap:wrap;font-size:var(--fs-caption);color:var(--sub)}" +
  ".ab-chart-legend i{display:inline-block;width:var(--s1);height:var(--s1);border-radius:var(--r1);" +
  "margin-right:var(--s1)}";

/** Everything the widget page is styled with. */
export const KIT_CSS = PLAIN + PARTS;
