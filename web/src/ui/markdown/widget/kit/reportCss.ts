/** The styles of the report parts (`report.ts`): theme variables only, one column on a narrow screen. */
export const REPORT_CSS = `
ab-hero{display:flex;align-items:center;justify-content:space-between;gap:var(--s3);margin:0 0 var(--s1);padding:var(--s3);border-radius:var(--r2);background:linear-gradient(120deg,var(--acc-soft),var(--raise));border:1px solid var(--line)}
.ab-hero-words{min-width:0;flex:1}
.ab-hero-kicker{color:var(--acc);font-size:var(--fs-caption);font-weight:600}
.ab-hero-title{font-size:2em;font-weight:600;line-height:1.25;letter-spacing:.02em}
.ab-hero-sub{color:var(--sub);margin-top:2px}
ab-score{display:inline-block;flex:none;width:112px;text-align:center;--tone:var(--acc)}
ab-score[data-tone=ok]{--tone:var(--st-ok)}
ab-score[data-tone=wait]{--tone:var(--st-wait)}
ab-score[data-tone=bad]{--tone:var(--st-error)}
ab-grid>ab-score{width:auto;background:var(--card);border:1px solid var(--line);border-radius:var(--r2);padding:var(--s2)}
ab-score svg{display:block;width:100%;max-width:112px;margin:0 auto}
.ab-score-ground,.ab-score-ring{fill:none;stroke-width:9;stroke:var(--line)}
.ab-score-ring{stroke:var(--tone);stroke-linecap:round}
.ab-score-value{fill:var(--ink);font-size:27px;font-weight:600;font-family:var(--font-ui)}
.ab-score-max{fill:var(--sub);font-size:11px;font-family:var(--font-ui)}
.ab-score-label{font-size:var(--fs-caption);color:var(--sub);margin-top:2px}
ab-parts{display:grid;grid-template-columns:repeat(auto-fit,minmax(104px,1fr));gap:var(--s1);margin:0 0 var(--s1)}
ab-parts>li{list-style:none;padding:var(--s2) var(--s1);text-align:center;background:var(--card);border:1px solid var(--line);border-radius:var(--r2)}
.ab-parts-key{font-size:1.9em;font-weight:600;line-height:1.3;color:var(--acc);overflow-wrap:normal}
.ab-parts-body{font-size:var(--fs-caption);color:var(--sub)}
.ab-parts-body b,.ab-parts-body strong{color:var(--ink)}
ab-parts>li[tone=ok] .ab-parts-key{color:var(--st-ok)}
ab-parts>li[tone=bad] .ab-parts-key{color:var(--st-error)}
ab-parts>li[tone=wait] .ab-parts-key{color:var(--st-wait)}
ab-rank{display:block;margin:0 0 var(--s1);background:var(--card);border:1px solid var(--line);border-radius:var(--r2);padding:var(--s1) var(--s2)}
ab-rank>li{list-style:none;display:grid;grid-template-columns:auto minmax(0,1fr) auto;gap:2px var(--s1);align-items:baseline;padding:var(--s1) 0}
.ab-rank-no{min-width:1.5em;color:var(--sub);font-variant-numeric:tabular-nums}
ab-rank>li:first-child .ab-rank-no{color:var(--acc);font-weight:600}
.ab-rank-value{font-weight:600;font-variant-numeric:tabular-nums}
ab-rank .ab-progress-track{grid-column:2/-1}
ab-pros,ab-cons{display:block;margin:0 0 var(--s1);padding:var(--s2);border-radius:var(--r2);background:var(--st-ok-bg)}
ab-cons{background:var(--st-error-bg)}
ab-pros>li,ab-cons>li{list-style:none;position:relative;padding:2px 0 2px var(--s3)}
ab-pros>li::before,ab-cons>li::before{position:absolute;left:0;font-weight:600;content:"✓";color:var(--st-ok)}
ab-cons>li::before{content:"✕";color:var(--st-error)}
ab-chart svg[data-round]{max-width:400px;margin:0 auto}
.ab-chart-web{fill:none;stroke:var(--line)}
@media (max-width:480px){ab-hero{padding:var(--s2);gap:var(--s2)}.ab-hero-title{font-size:1.6em}ab-hero ab-score{width:88px}
ab-grid:has(>ab-score){grid-template-columns:repeat(2,minmax(0,1fr))}
ab-parts{grid-template-columns:repeat(auto-fit,minmax(64px,1fr))}}
`;
