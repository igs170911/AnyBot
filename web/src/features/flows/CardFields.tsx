import { useT } from "../../i18n";
import type { Bot, Provider } from "../../lib/api";
import type { FlowNode, NodeKind } from "../../lib/api/flows";
import { FieldRow } from "../../ui/FieldRow";
import { Segmented } from "../../ui/Segmented";
import { Select } from "../../ui/Select";
import { TextArea } from "../../ui/TextArea";
import { Toggle } from "../../ui/Toggle";
import { MaterialField } from "./MaterialField";
import { ModelField } from "./ModelField";
import { TimedFields } from "./TimedFields";
import { triggerSub } from "./triggers";

type Patch = (p: Partial<NodeKind>) => void;

function Words({
  label,
  value,
  set,
}: {
  label: string;
  value: string;
  set: (v: string) => void;
}) {
  return (
    <FieldRow label={label} stacked>
      <TextArea
        aria-label={label}
        rows={4}
        value={value}
        onChange={(e) => set(e.target.value)}
      />
    </FieldRow>
  );
}

function BotPick({
  label,
  bots,
  value,
  set,
  none,
}: {
  label: string;
  bots: Bot[];
  value: number | null;
  set: (v: number | null) => void;
  /** The line for 「no Bot」, when that is allowed. */
  none?: string;
}) {
  const t = useT();
  const opts = bots
    .filter((b) => b.kind === "bot")
    .map((b) => ({ value: String(b.id), label: b.name }));
  const gone = value && !opts.some((o) => o.value === String(value));
  return (
    <FieldRow label={label} stacked>
      <Select
        label={label}
        value={value ? String(value) : ""}
        placeholder={gone ? t("flows.botGone") : t("flows.pickBot")}
        options={none ? [{ value: "", label: none }, ...opts] : opts}
        onChange={(v) => set(v ? Number(v) : null)}
      />
    </FieldRow>
  );
}

/** The settings of one card, by its kind (FR-wf-4 to 9). */
export function CardFields({
  node,
  bots,
  providers,
  patch,
}: {
  node: FlowNode;
  bots: Bot[];
  providers: Provider[];
  patch: Patch;
}) {
  const t = useT();
  const f = (k: string) => t(`flows.field.${k}` as never);
  switch (node.type) {
    case "trigger":
      return node.on === "schedule" && node.rule ? (
        <TimedFields
          rule={node.rule}
          missed={node.missed ?? "once"}
          patch={patch}
        />
      ) : (
        <p className="sub">{triggerSub(node.on)}</p>
      );
    case "prompt":
      return (
        <Words
          label={f("text")}
          value={node.text}
          set={(text) => patch({ text })}
        />
      );
    case "material":
      return (
        <MaterialField files={node.files} set={(files) => patch({ files })} />
      );
    case "bot":
      return (
        <>
          <BotPick
            label={f("bot")}
            bots={bots}
            value={node.bot}
            set={(bot) => patch({ bot: bot ?? 0 })}
          />
          <Words
            label={f("task")}
            value={node.task}
            set={(task) => patch({ task })}
          />
          <Toggle
            label={t("flows.handFiles")}
            on={node.files}
            onChange={(files) => patch({ files })}
          />
        </>
      );
    case "model":
      return (
        <>
          <ModelField
            label={f("model")}
            providers={providers}
            value={node}
            pick={(provider_id, model) => patch({ provider_id, model })}
          />
          <Words
            label={f("system")}
            value={node.system}
            set={(system) => patch({ system })}
          />
          <Words
            label={f("prompt")}
            value={node.prompt}
            set={(prompt) => patch({ prompt })}
          />
        </>
      );
    case "check": {
      const j = node.judge;
      return (
        <>
          <Words
            label={f("condition")}
            value={node.condition}
            set={(condition) => patch({ condition })}
          />
          <FieldRow label={f("judge")} stacked>
            <Segmented
              label={f("judge")}
              value={j.by}
              options={[
                { value: "bot", label: t("flows.field.judgeBy.bot") },
                { value: "model", label: t("flows.field.judgeBy.model") },
              ]}
              onChange={(by) => {
                const m = providers[0];
                const bot = bots.find((b) => b.kind === "bot")?.id ?? 0;
                patch({
                  judge:
                    by === "bot"
                      ? { by, bot }
                      : {
                          by,
                          provider_id: m?.id ?? 0,
                          model: m?.models[0] ?? "",
                        },
                });
              }}
            />
          </FieldRow>
          {j.by === "bot" ? (
            <BotPick
              label={f("bot")}
              bots={bots}
              value={j.bot}
              set={(bot) => patch({ judge: { by: "bot", bot: bot ?? 0 } })}
            />
          ) : (
            <ModelField
              label={f("model")}
              providers={providers}
              value={j}
              pick={(provider_id, model) =>
                patch({ judge: { by: "model", provider_id, model } })
              }
            />
          )}
        </>
      );
    }
    case "approve":
      return (
        <Words
          label={f("ask")}
          value={node.prompt}
          set={(prompt) => patch({ prompt })}
        />
      );
    case "output":
      return (
        <>
          <BotPick
            label={f("outBot")}
            bots={bots}
            value={node.bot}
            none={f("outBotNone")}
            set={(bot) => patch({ bot })}
          />
          <Toggle
            label={f("notify")}
            on={node.notify}
            onChange={(notify) => patch({ notify })}
          />
          <Toggle
            label={f("save")}
            on={node.save}
            onChange={(save) => patch({ save })}
          />
          <Words
            label={t("flows.field.outText", {
              mark: `{${t("flows.field.resultWord")}}`,
            })}
            value={node.text}
            set={(text) => patch({ text })}
          />
        </>
      );
  }
}
