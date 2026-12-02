/** A translated sentence with one `<code>` in it: translate with the marker, then split. */
export const MARK = "\u0000";

export function WithCode({ text, code }: { text: string; code: string }) {
  const [before = "", after = ""] = text.split(MARK);
  return (
    <>
      {before}
      <code>{code}</code>
      {after}
    </>
  );
}
