/** A Jupyter notebook read down to what the preview shows: cells in order, each with its text and outputs. */

export type NbOutput =
  | { kind: "text"; text: string }
  | { kind: "image"; src: string };

export type NbCell =
  | { kind: "markdown"; text: string }
  | { kind: "code"; text: string; outputs: NbOutput[] };

export type Notebook = { lang: string; cells: NbCell[] };

type Json = Record<string, unknown>;

/** A string, or the lines of one that a notebook stores as a list. */
function joined(v: unknown): string {
  if (typeof v === "string") return v;
  if (Array.isArray(v)) return v.map(String).join("");
  return "";
}

// Terminal colour codes in tracebacks
const ANSI = new RegExp(`${String.fromCharCode(27)}\\[[0-9;]*m`, "g");

const PICTURES = ["image/png", "image/jpeg", "image/gif"];

function output(o: Json): NbOutput | null {
  if (o.output_type === "stream") return { kind: "text", text: joined(o.text) };
  if (o.output_type === "error") {
    const trace = Array.isArray(o.traceback) ? o.traceback.join("\n") : "";
    return { kind: "text", text: trace.replace(ANSI, "") };
  }
  const data = (o.data ?? {}) as Json;
  for (const type of PICTURES) {
    const b64 = joined(data[type]).replace(/\s+/g, "");
    if (b64) return { kind: "image", src: `data:${type};base64,${b64}` };
  }
  const text = joined(data["text/plain"]);
  return text ? { kind: "text", text } : null;
}

/** The notebook in `source` (its JSON text), or null when it is not one. */
export function parseNotebook(source: string): Notebook | null {
  let nb: Json;
  try {
    nb = JSON.parse(source) as Json;
  } catch {
    return null;
  }
  if (!nb || !Array.isArray(nb.cells)) return null;
  const meta = (nb.metadata ?? {}) as Json;
  const lang = String(
    (meta.language_info as Json | undefined)?.name ??
      (meta.kernelspec as Json | undefined)?.language ??
      "python",
  );
  const cells: NbCell[] = [];
  for (const c of nb.cells as Json[]) {
    const text = joined(c.source);
    if (c.cell_type === "markdown") cells.push({ kind: "markdown", text });
    else if (c.cell_type === "code") {
      const outs = Array.isArray(c.outputs) ? (c.outputs as Json[]) : [];
      const outputs = outs.map(output).filter((x): x is NbOutput => x !== null);
      cells.push({ kind: "code", text, outputs });
    }
  }
  return { lang, cells };
}
