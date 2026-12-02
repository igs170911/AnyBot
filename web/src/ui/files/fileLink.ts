/** The id of a file in a link a Bot wrote, if the link points at one of its output files. */
export function fileIdOf(href: string | undefined): string | null {
  if (!href) return null;
  const m =
    /^(?:https?:\/\/[^/]+)?\/?(?:api\/)?files\/([0-9a-f]{32})(?:\/content)?(?:[?#].*)?$/.exec(
      href,
    );
  return m?.[1] ?? null;
}
