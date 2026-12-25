/** One line of a file's change, with its number in the file as it is now (as it was, when gone). */
export type PatchLine = {
  kind: "gap" | "same" | "add" | "del";
  no: number;
  text: string;
};

const HUNK = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/;

/** The lines of a patch, numbered. A `gap` stands where unchanged lines were left out. */
export function patchLines(patch: string): PatchLine[] {
  const out: PatchLine[] = [];
  let was = 1;
  let now = 1;
  for (const raw of patch.replace(/\n$/, "").split("\n")) {
    const hunk = HUNK.exec(raw);
    if (hunk) {
      was = Number(hunk[1]);
      now = Number(hunk[2]);
      if (out.length > 0 || now > 1)
        out.push({ kind: "gap", no: now, text: "" });
      continue;
    }
    const text = raw.slice(1);
    if (raw.startsWith("+")) out.push({ kind: "add", no: now++, text });
    else if (raw.startsWith("-")) out.push({ kind: "del", no: was++, text });
    else if (raw.startsWith(" ")) {
      out.push({ kind: "same", no: now++, text });
      was++;
    }
    // the rest is git's own remark that a file ends without a line break
  }
  return out;
}
