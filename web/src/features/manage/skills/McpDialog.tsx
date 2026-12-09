import { useState } from "react";
import { t, useT } from "../../../i18n";
import { api, type Bot, type McpServer } from "../../../lib/api";
import { secretsApi } from "../../../lib/secretsApi";
import { Dialog } from "../../../ui/Dialog";
import { FieldRow } from "../../../ui/FieldRow";
import { Segmented } from "../../../ui/Segmented";
import { TextArea } from "../../../ui/TextArea";
import { TextField } from "../../../ui/TextField";
import { Toggle } from "../../../ui/Toggle";
import { saving } from "../../../ui/toastStore";
import { McpPairs } from "./McpPairs";
import {
  inputOf,
  problem,
  resolvePairs,
  secretIds,
  secretName,
  startDraft,
} from "./mcpForm";

/** Add an MCP server, or edit one: its setup, and which Bots get it. */
export function McpDialog({
  server,
  bots,
  onClose,
  onSaved,
}: {
  server: McpServer | null;
  bots: Bot[];
  onClose: () => void;
  /** Called with the id and name once it is saved; the page then tests the connection. */
  onSaved: (id: number, name: string) => void;
}) {
  useT();
  const [d, setD] = useState(() => startDraft(server));
  const [busy, setBusy] = useState(false);
  const set = (p: Partial<typeof d>) => setD((x) => ({ ...x, ...p }));
  const missing = problem(d);
  const stdio = d.transport === "stdio";

  async function save() {
    setBusy(true);
    const name = d.name.trim();
    const store = async (key: string, value: string) =>
      (
        await secretsApi.add({
          kind: "service_key",
          name: secretName(name, key),
          hint: "",
          bots: [],
          value,
        })
      ).secret.id;
    const id = await saving(async () => {
      const env = await resolvePairs(d.env, store);
      const headers = await resolvePairs(d.headers, store);
      const input = inputOf(d, env, headers, server?.enabled ?? true);
      if (!server) return (await api.mcp.add({ ...input, bots: d.bots })).id;
      await api.mcp.change(server.id, input);
      await api.mcp.setBots(server.id, d.bots);
      // a secret this server no longer refers to is not kept in the vault
      const kept = [...secretIds(input.env), ...secretIds(input.headers)];
      const old = [...secretIds(server.env), ...secretIds(server.headers)];
      for (const o of old.filter((i) => !kept.includes(i)))
        await secretsApi.remove(o).catch(() => {});
      return server.id;
    });
    setBusy(false);
    if (id !== undefined) onSaved(id, name);
  }

  const title = server ? t("mcp.dialog.edit") : t("mcp.dialog.add");
  return (
    <Dialog
      title={title}
      label={title}
      onClose={onClose}
      confirm={{
        label: t("mcp.dialog.save"),
        disabled: busy || missing !== "",
        onClick: () => void save(),
      }}
    >
      <FieldRow label={t("mcp.dialog.name")} stacked>
        <TextField
          aria-label={t("mcp.dialog.name")}
          className="mono"
          value={d.name}
          placeholder={t("mcp.dialog.namePlaceholder")}
          error={
            missing === "name" && d.name !== ""
              ? t("mcp.dialog.nameHelp")
              : undefined
          }
          onChange={(e) => set({ name: e.target.value })}
        />
      </FieldRow>
      <Segmented
        label={t("mcp.dialog.transport")}
        value={d.transport}
        options={[
          { value: "stdio", label: t("mcp.stdio") },
          { value: "http", label: t("mcp.http") },
        ]}
        onChange={(transport) => set({ transport })}
      />
      {stdio ? (
        <>
          <FieldRow label={t("mcp.dialog.command")} stacked>
            <TextField
              aria-label={t("mcp.dialog.command")}
              className="mono"
              value={d.command}
              placeholder={t("mcp.dialog.commandPlaceholder")}
              onChange={(e) => set({ command: e.target.value })}
            />
          </FieldRow>
          <FieldRow label={t("mcp.dialog.args")} stacked>
            <TextArea
              aria-label={t("mcp.dialog.args")}
              className="mono"
              rows={3}
              value={d.args}
              onChange={(e) => set({ args: e.target.value })}
            />
          </FieldRow>
          <McpPairs
            label={t("mcp.dialog.env")}
            rows={d.env}
            onChange={(env) => set({ env })}
          />
        </>
      ) : (
        <>
          <FieldRow label={t("mcp.dialog.url")} stacked>
            <TextField
              aria-label={t("mcp.dialog.url")}
              className="mono"
              value={d.url}
              placeholder="https://"
              onChange={(e) => set({ url: e.target.value })}
            />
          </FieldRow>
          <McpPairs
            label={t("mcp.dialog.headers")}
            rows={d.headers}
            onChange={(headers) => set({ headers })}
          />
        </>
      )}
      <fieldset className="mcp-bots">
        <legend>{t("mcp.dialog.bots")}</legend>
        {bots.length === 0 && <p className="sub">{t("mcp.dialog.noBot")}</p>}
        {bots.map((b) => (
          <FieldRow key={b.id} label={b.name}>
            <Toggle
              label={b.name}
              on={d.bots.includes(b.id)}
              onChange={(on) =>
                set({
                  bots: on
                    ? [...d.bots, b.id]
                    : d.bots.filter((x) => x !== b.id),
                })
              }
            />
          </FieldRow>
        ))}
      </fieldset>
    </Dialog>
  );
}
