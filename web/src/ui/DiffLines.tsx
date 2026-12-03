import "./parts.css";

/**
 * Lines of a text difference: `+ …` is green, `- …` is red, the rest is plain.
 * Code font; long lines wrap.
 */
export function DiffLines({ lines }: { lines: string[] }) {
  const seen = new Map<string, number>();
  return (
    <pre className="ui-diff">
      {lines.map((line) => {
        const nth = (seen.get(line) ?? 0) + 1;
        seen.set(line, nth);
        return (
          <code
            key={`${nth}:${line}`}
            className={
              line.startsWith("+")
                ? "add"
                : line.startsWith("-")
                  ? "del"
                  : undefined
            }
          >
            {line}
            {"\n"}
          </code>
        );
      })}
    </pre>
  );
}
