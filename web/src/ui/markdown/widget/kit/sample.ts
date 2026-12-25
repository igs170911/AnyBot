/** A sample interactive block that uses every part of the kit, in the words given (for `#/design` and tests). */

/** The words of the sample, already translated. */
export type SampleWords = {
  fans: string;
  posts: string;
  reach: string;
  /** The day names, comma separated. */
  days: string;
  goal: string;
  steps: [string, string, string];
  pick: string;
  v1: string;
  v2: string;
  v1Body: string;
  v2Body: string;
  use: string;
  done: string;
};

const esc = (s: string) =>
  s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

export function kitSample(w: SampleWords): string {
  const reach = {
    labels: w.days.split(","),
    series: [{ name: w.reach, values: [120, 340, 260, 510, 430] }],
  };
  const [s1, s2, s3] = w.steps.map(esc);
  const sides = {
    labels: w.days.split(","),
    values: [80, 60, 90, 70, 50],
  };
  return (
    `<ab-hero kicker="${esc(w.goal)}" title="${esc(w.fans)}" sub="${esc(w.v1Body)}"><ab-score value="82" label="${esc(w.reach)}"></ab-score></ab-hero>` +
    `<ab-parts><li key="A"><b>${s1}</b></li><li key="B" tone="ok">${s2}</li><li key="C" tone="bad">${s3}</li></ab-parts>` +
    `<ab-grid cols="2"><ab-pros><li>${esc(w.v1)}</li><li>${esc(w.v1Body)}</li></ab-pros>` +
    `<ab-cons><li>${esc(w.v2)}</li><li>${esc(w.v2Body)}</li></ab-cons></ab-grid>` +
    `<ab-grid cols="2"><ab-rank><li value="42">${s2}</li><li value="96">${s1}</li><li value="17">${s3}</li></ab-rank>` +
    `<ab-chart type="radar">${esc(JSON.stringify(sides))}</ab-chart></ab-grid>` +
    `<ab-grid cols="3">` +
    `<ab-stat label="${esc(w.fans)}" value="1,204" delta="+12%"></ab-stat>` +
    `<ab-stat label="${esc(w.posts)}" value="18" delta="-2"></ab-stat>` +
    `<ab-card title="${esc(w.goal)}"><ab-progress value="18" max="100"></ab-progress>` +
    `<ab-badge tone="ok">${esc(w.done)}</ab-badge></ab-card>` +
    `</ab-grid>` +
    `<ab-chart type="bar" title="${esc(w.reach)}">${esc(JSON.stringify(reach))}</ab-chart>` +
    `<ab-steps><li done>${s1}</li><li now>${s2}</li><li>${s3}</li></ab-steps>` +
    `<h3>${esc(w.pick)}</h3>` +
    `<ab-grid cols="2"><ab-stepper label="${esc(w.goal)}" min="1" value="18"></ab-stepper><ab-rating label="${esc(w.pick)}"></ab-rating></ab-grid>` +
    `<ab-grid cols="2">` +
    `<ab-choice title="${esc(w.v1)}" send="${esc(`${w.use}: ${w.v1}`)}">${esc(w.v1Body)}</ab-choice>` +
    `<ab-choice title="${esc(w.v2)}" send="${esc(`${w.use}: ${w.v2}`)}">${esc(w.v2Body)}</ab-choice>` +
    `</ab-grid>`
  );
}
