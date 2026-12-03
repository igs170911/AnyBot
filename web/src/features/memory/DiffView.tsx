import type { DiffLine } from "../../lib/memoryApi";

/** Give each line a key from its words and how many times they came before (lines repeat). */
function keyed(lines: DiffLine[]): (DiffLine & { key: string })[] {
  const seen = new Map<string, number>();
  return lines.map((l) => {
    const base = `${l.op}${l.text}`;
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    return { ...l, key: `${base}#${n}` };
  });
}

const MARK = { "=": "", "+": "＋", "-": "－" } as const;
const CLASS = { "=": "same", "+": "add", "-": "del" } as const;

/** What one version changed, line by line: added lines green with 「＋」, taken-out lines red with 「－」. */
export function DiffView({ lines }: { lines: DiffLine[] }) {
  return (
    <ul className="mem-diff">
      {keyed(lines).map((l) => (
        <li
          key={l.key}
          className={`mem-diff-line mem-diff-${CLASS[l.op]}`}
          data-op={l.op}
        >
          <span aria-hidden="true">{MARK[l.op]}</span>
          {l.text || " "}
        </li>
      ))}
    </ul>
  );
}
