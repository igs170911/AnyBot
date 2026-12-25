/** Lines added and taken away: 「+12 −3」. */
export function Counts({ added, removed }: { added: number; removed: number }) {
  return (
    <span className="changes-counts">
      <span className="diff-add">+{added}</span>{" "}
      <span className="diff-del">−{removed}</span>
    </span>
  );
}
