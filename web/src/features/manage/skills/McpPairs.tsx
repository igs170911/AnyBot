import { Plus, X } from "lucide-react";
import { useT } from "../../../i18n";
import { Button } from "../../../ui/Button";
import { IconButton } from "../../../ui/IconButton";
import { Tag } from "../../../ui/Tag";
import { TextField } from "../../../ui/TextField";
import { Toggle } from "../../../ui/Toggle";
import { newPair, type Pair } from "./mcpForm";

/** The rows of the environment variables or headers: name, value, and whether the value is kept as a secret. */
export function McpPairs({
  label,
  rows,
  onChange,
}: {
  label: string;
  rows: Pair[];
  onChange: (rows: Pair[]) => void;
}) {
  const tr = useT();
  const set = (id: number, p: Partial<Pair>) =>
    onChange(rows.map((r) => (r.id === id ? { ...r, ...p } : r)));
  return (
    <fieldset className="mcp-pairs">
      <legend>{label}</legend>
      {rows.map((r) => {
        const kept = r.secret && r.ref !== null && r.value === "";
        return (
          <div className="mcp-pair" key={r.id}>
            <TextField
              aria-label={tr("mcp.dialog.key")}
              className="mono"
              value={r.key}
              onChange={(e) => set(r.id, { key: e.target.value })}
            />
            {kept ? (
              <span className="mcp-pair-kept">
                <Tag>{tr("mcp.dialog.stored")}</Tag>
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => set(r.id, { ref: null })}
                >
                  {tr("mcp.dialog.replace")}
                </Button>
              </span>
            ) : (
              <TextField
                aria-label={tr("mcp.dialog.value")}
                className="mono"
                type={r.secret ? "password" : "text"}
                autoComplete="off"
                value={r.value}
                onChange={(e) => set(r.id, { value: e.target.value })}
              />
            )}
            <span className="mcp-pair-secret">
              <Toggle
                label={`${tr("mcp.dialog.secret")} ${r.key}`.trim()}
                on={r.secret}
                onChange={(on) =>
                  set(r.id, {
                    secret: on,
                    ref: on ? r.ref : null,
                    value: on && r.ref !== null ? "" : r.value,
                  })
                }
              />
              <span className="sub">{tr("mcp.dialog.secret")}</span>
            </span>
            <IconButton
              icon={X}
              label={tr("mcp.dialog.removeRow")}
              onClick={() => onChange(rows.filter((x) => x.id !== r.id))}
            />
          </div>
        );
      })}
      <Button
        size="sm"
        variant="ghost"
        onClick={() => onChange([...rows, newPair()])}
      >
        <Plus size={16} aria-hidden="true" />
        {tr("mcp.dialog.addRow")}
      </Button>
    </fieldset>
  );
}
