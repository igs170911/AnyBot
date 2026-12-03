/** A moment as the skills page shows it: `12/3 14:05`. */
export function when(ms: number): string {
  return new Date(ms).toLocaleString("en-US", {
    month: "numeric",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
}

/** The words of a version note (`edit`, `restore 2`) as a key and its parameter. */
export function noteOf(
  note: string,
):
  | { key: "edit" | "install" | "update" | "seed"; n?: undefined }
  | { key: "restore"; n: string }
  | null {
  const m = note.match(/^restore (\d+)$/);
  if (m?.[1]) return { key: "restore", n: m[1] };
  if (
    note === "edit" ||
    note === "install" ||
    note === "update" ||
    note === "seed"
  )
    return { key: note };
  return null;
}
