import { useMemo } from "react";

/** Cells and rows carry their position as an id: the table never reorders. */
function withIds<T>(items: T[]): { id: number; v: T }[] {
  return items.map((v, id) => ({ id, v }));
}

/** Rows as a table; the first row is the header. */
export function Table({ rows }: { rows: string[][] }) {
  const [head, ...body] = useMemo(() => withIds(rows), [rows]);
  return (
    <div className="fp-table">
      <table>
        <thead>
          <tr>
            {withIds(head?.v ?? []).map((c) => (
              <th key={c.id}>{c.v}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {body.map((r) => (
            <tr key={r.id}>
              {withIds(r.v).map((c) => (
                <td key={c.id}>{c.v}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
