/**
 * What 「⋯ › 排程這則」 hands to the 「＋ 排程」 form on the schedule page
 * (wiki 17 FR-sch-19): who and what, taken once when the page opens.
 */
export type ScheduleDraft = { bot: number; task: string };

let draft: ScheduleDraft | null = null;

export function setScheduleDraft(d: ScheduleDraft) {
  draft = d;
}

/** The draft waiting for the form, cleared as it is read. */
export function takeScheduleDraft(): ScheduleDraft | null {
  const d = draft;
  draft = null;
  return d;
}
