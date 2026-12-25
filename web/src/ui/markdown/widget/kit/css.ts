/**
 * The widget page's styles: plain HTML (headings, tables, buttons, inputs) looks like AnyBot without any
 * styling of its own, and the kit's `ab-` parts are laid out. Only theme variables, so light and dark follow.
 */

import { REPORT_CSS } from "./reportCss";

const PLAIN =
  "body{padding:var(--s3);overflow-wrap:anywhere}body.bare{padding:0}body>:last-child{margin-bottom:0}*{box-sizing:border-box}" +
  "h1,h2,h3{margin:var(--s2) 0 var(--s1);font-weight:600;line-height:1.3}" +
  "h1{font-size:var(--fs-section)}h2,h3{font-size:var(--fs-body)}" +
  "p{margin:0 0 var(--s1)}a{color:var(--blue);text-decoration:none}a:hover{text-decoration:underline}" +
  "img{max-width:100%;height:auto;border-radius:var(--r2);display:block}" +
  "table{border-collapse:collapse;width:100%;margin:var(--s1) 0;font-variant-numeric:tabular-nums}" +
  "th,td{border-bottom:1px solid var(--line);padding:var(--s1) var(--s2);text-align:left;vertical-align:top}" +
  "thead th{background:var(--raise);color:var(--sub);font-weight:600;font-size:var(--fs-caption)}" +
  "tbody tr:hover{background:var(--acc-soft)}" +
  "button{cursor:pointer;padding:var(--s1) var(--s2);border:1px solid var(--line);border-radius:var(--r1);" +
  "background:var(--card);color:var(--ink);transition:border-color .15s}" +
  "button:hover{border-color:var(--acc)}" +
  "button.primary{background:var(--acc);border-color:var(--acc);color:var(--paper)}" +
  "input,select,textarea{font:inherit;color:var(--ink);background:var(--card);border:1px solid var(--line);" +
  "border-radius:var(--r1);padding:var(--s1) var(--s2)}" +
  "input:focus,select:focus,textarea:focus{outline:none;border-color:var(--acc)}" +
  "code{font-family:var(--mono);font-size:var(--fs-caption);background:var(--raise);padding:0 var(--s1);border-radius:var(--r1)}";

const PARTS =
  "ab-card,ab-choice{display:block;background:var(--card);border:1px solid var(--line);border-radius:var(--r2);" +
  "padding:var(--s2);margin:0 0 var(--s1)}" +
  "ab-card[tone=ok]{border-left:2px solid var(--st-ok)}ab-card[tone=bad]{border-left:2px solid var(--st-error)}" +
  "ab-card[tone=wait]{border-left:2px solid var(--st-wait)}ab-card[tone=acc]{border-left:2px solid var(--acc)}" +
  ".ab-card-title{font-weight:600;margin:0 0 var(--s1)}" +
  "ab-choice{cursor:pointer}ab-choice:hover,ab-choice:focus-visible{border-color:var(--acc);outline:none}" +
  "ab-choice[data-picked]{border-color:var(--acc);background:var(--acc-soft)}" +
  "ab-grid{display:grid;gap:var(--s1);margin:0 0 var(--s1);grid-template-columns:repeat(var(--ab-cols,3),minmax(0,1fr))}" +
  "@media (max-width:480px){ab-grid{grid-template-columns:minmax(0,1fr)}" +
  "ab-grid:has(>ab-stat){grid-template-columns:repeat(2,minmax(0,1fr))}" +
  "ab-grid>ab-stat:last-child:nth-child(odd){grid-column:1/-1}}" +
  "ab-grid>*{margin:0;min-width:0}ab-card>ab-card,ab-card>ab-checklist,ab-card>ab-tabs{border:0;padding-inline:0}" +
  "ab-stat{display:block;background:var(--card);border:1px solid var(--line);border-radius:var(--r2);padding:var(--s2)}" +
  ".ab-stat-label{color:var(--sub);font-size:var(--fs-caption)}" +
  ".ab-stat-value{font-size:var(--fs-h1,1.4em);font-variant-numeric:tabular-nums;font-weight:600;line-height:1.3}" +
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
  "margin-right:var(--s1)}" +
  "ab-collapse{display:block;background:var(--card);border:1px solid var(--line);border-radius:var(--r2);" +
  "margin:0 0 var(--s1);overflow:hidden}" +
  ".ab-collapse-head{display:flex;align-items:center;gap:var(--s1);width:100%;text-align:left;border:0;" +
  "border-radius:0;background:transparent;padding:var(--s2);font-weight:600;color:var(--ink)}" +
  ".ab-collapse-head:hover{background:var(--raise)}" +
  ".ab-collapse-caret{display:inline-block;color:var(--sub);transition:transform .15s}" +
  ".ab-collapse-head[aria-expanded=true] .ab-collapse-caret{transform:rotate(90deg)}" +
  ".ab-collapse-body{padding:0 var(--s2) var(--s2);border-top:1px solid var(--line)}" +
  ".ab-collapse-body>*:first-child{margin-top:var(--s1)}" +
  "ab-filter{display:block;margin:0 0 var(--s1)}" +
  ".ab-filter-bar{display:flex;gap:var(--s1);flex-wrap:wrap;margin:0 0 var(--s2)}" +
  ".ab-filter-pill{border-radius:var(--r3);padding:var(--s1) var(--s2);font-size:var(--fs-caption);" +
  "background:var(--raise);border:1px solid var(--line);color:var(--sub)}" +
  ".ab-filter-pill[aria-pressed=true]{background:var(--acc);border-color:var(--acc);color:var(--paper)}" +
  "ab-table{display:block;background:var(--card);border:1px solid var(--line);border-radius:var(--r2);" +
  "padding:var(--s2);margin:0 0 var(--s1);overflow-x:auto}" +
  "ab-table table{margin:0}" +
  ".ab-table-tools{display:flex;gap:var(--s1);align-items:center;margin:0 0 var(--s2)}" +
  ".ab-table-search{flex:1;min-width:0}" +
  ".ab-table-export{font-size:var(--fs-caption);white-space:nowrap}" +
  "ab-table th[data-sortable]{cursor:pointer;user-select:none}" +
  "ab-table th[data-sortable]:hover{color:var(--ink)}" +
  "ab-table th[data-sort=asc]::after{content:' ▲';color:var(--acc)}" +
  "ab-table th[data-sort=desc]::after{content:' ▼';color:var(--acc)}" +
  "ab-checklist{display:block;background:var(--card);border:1px solid var(--line);border-radius:var(--r2);" +
  "padding:var(--s2);margin:0 0 var(--s1)}" +
  ".ab-check-count{font-size:var(--fs-caption);color:var(--sub);margin:0 0 var(--s1);font-variant-numeric:tabular-nums}" +
  ".ab-check-list{list-style:none;margin:0;padding:0;display:flex;flex-direction:column;gap:var(--s1)}" +
  ".ab-check-row{min-height:2.5em;display:flex;align-items:center;gap:var(--s1);cursor:pointer}" +
  ".ab-check-row input{accent-color:var(--acc)}.ab-check-row[data-done] .ab-check-text{text-decoration:line-through;color:var(--sub)}" +
  "ab-slider{display:block;margin:0 0 var(--s2)}" +
  ".ab-slider-head{display:flex;justify-content:space-between;align-items:baseline;margin:0 0 var(--s1)}" +
  ".ab-slider-label{font-size:var(--fs-caption);color:var(--sub)}" +
  ".ab-slider-val{font-weight:600;font-variant-numeric:tabular-nums}" +
  ".ab-slider-range{width:100%;accent-color:var(--acc);cursor:pointer;padding:0;border:0;background:transparent}" +
  ".ab-chart-head{display:flex;justify-content:space-between;align-items:center;gap:var(--s1);margin:0 0 var(--s1)}" +
  ".ab-chart-head .ab-card-title{margin:0}" +
  ".ab-chart-export{font-size:var(--fs-caption)}" +
  ".ab-chart-key{border:1px solid transparent;background:transparent;padding:0 var(--s1);font-size:var(--fs-caption);color:var(--sub)}" +
  ".ab-chart-key[aria-pressed=false]{opacity:.4;text-decoration:line-through}" +
  "ab-form{display:block;background:var(--card);border:1px solid var(--line);border-radius:var(--r2);" +
  "padding:var(--s2);margin:0 0 var(--s1)}" +
  ".ab-form{display:flex;flex-direction:column;gap:var(--s1)}" +
  ".ab-form-err{color:var(--st-error);background:var(--st-error-bg);padding:var(--s1) var(--s2);border-radius:var(--r1);font-size:var(--fs-caption)}" +
  ".ab-form-actions{display:flex;gap:var(--s1);margin-top:var(--s1)}" +
  "ab-diff{display:block;background:var(--card);border:1px solid var(--line);border-radius:var(--r2);" +
  "margin:0 0 var(--s1);overflow-x:auto;font-family:var(--mono);font-size:var(--fs-caption)}" +
  ".ab-diff-line{display:flex;gap:var(--s1);padding:0 var(--s2);white-space:pre}" +
  ".ab-diff-op{width:var(--s2);flex:none;color:var(--sub)}" +
  ".ab-diff-add{background:var(--st-ok-bg);color:var(--st-ok)}" +
  ".ab-diff-del{background:var(--st-error-bg);color:var(--st-error)}";

/** Everything the widget page is styled with. */
const INLINE =
  "body>ab-card:only-child:not([tone]),body>ab-checklist:only-child{border:0;padding:0;margin:0}" +
  "ab-card>ab-checklist:last-child{margin-bottom:0;padding-bottom:0}" +
  ".ab-check-row{padding-block:2px}.ab-check-row input{width:1.05em;height:1.05em;margin:0}";

const CONTROLS = `
[hidden]{display:none!important}
:focus-visible{outline:2px solid var(--acc);outline-offset:2px}
input,select,textarea,fieldset,button{min-width:0;max-width:100%}
button:disabled{cursor:default;opacity:.55}
.ab-form{gap:var(--s2)}
.ab-field,ab-quiz{display:grid;gap:var(--s1);min-inline-size:0;margin:0;border:0;padding:0}
.ab-field>span,.ab-field>label,.ab-field legend{font-weight:600;padding:0}
.ab-field legend{margin-bottom:var(--s1)}
.ab-field>input,.ab-field>select,.ab-field>textarea{width:100%;min-height:2.6em}
.ab-field>textarea{resize:vertical}
.ab-field input[type=color]{padding:2px}
ab-switch .ab-field{display:flex;align-items:center;justify-content:space-between;cursor:pointer}
ab-switch input[role=switch]{appearance:none;min-height:0;width:2.7em;height:1.6em;padding:2px;cursor:pointer;border-radius:2em;background:var(--raise);margin:0}
ab-switch input:checked{background:var(--acc);border-color:var(--acc)}
ab-switch input:before{content:"";display:block;height:100%;aspect-ratio:1;border-radius:50%;background:var(--sub)}
ab-switch input:checked:before{margin-left:auto;background:var(--paper)}
.ab-options,.ab-stepper,.ab-pages{display:flex;align-items:center;gap:var(--s1)}
.ab-options{flex-wrap:wrap}
.ab-options label{position:relative;cursor:pointer}
.ab-options input{position:absolute;inset:0;width:100%;height:100%;opacity:0;cursor:pointer;margin:0}
.ab-options span{display:block;border:1px solid var(--line);border-radius:2em;padding:var(--s1) var(--s2)}
.ab-options input:checked+span,ab-quiz [aria-pressed=true]{background:var(--acc-soft);border-color:var(--acc);color:var(--ink)}
.ab-options input:focus-visible+span{outline:2px solid var(--acc);outline-offset:2px}
.ab-options input:disabled+span{opacity:.5}
ab-rating .ab-options{gap:0}
ab-rating .ab-options label span{font-size:var(--fs-section);color:var(--sub);padding:var(--s1);background:transparent;border-color:transparent}
ab-rating .ab-options [data-lit] span{color:var(--amber)}
.ab-stepper input{width:5em;text-align:center;appearance:textfield}
.ab-stepper input::-webkit-inner-spin-button{appearance:none}
.ab-stepper button,.ab-pages button{min-width:2.7em;min-height:2.7em}
.ab-pages{margin-top:var(--s1);justify-content:center;font-variant-numeric:tabular-nums}
ab-carousel,ab-sparkline,ab-timeline{display:block}
ab-timeline{padding-left:var(--s1)}
ab-timeline>li{display:block;position:relative;border-left:1px solid var(--line);padding:0 0 var(--s2) var(--s2)}
ab-timeline>li:before{content:"";position:absolute;top:.55em;left:-.3em;width:.6em;height:.6em;border-radius:50%;background:var(--acc)}
ab-timeline time{display:block;color:var(--sub);font-size:var(--fs-caption)}
ab-sparkline svg{display:block;width:100%;max-height:6em}
ab-quiz button{text-align:left}
ab-quiz output[data-ok=true]{color:var(--ok)}
ab-quiz output[data-ok=false]{color:var(--bad)}
`;

export const KIT_CSS = PLAIN + PARTS + INLINE + CONTROLS + REPORT_CSS;
