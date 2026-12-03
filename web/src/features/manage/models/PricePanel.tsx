import { useEffect, useState } from "react";
import { useT } from "../../../i18n";
import { activityApi } from "../../../lib/activityApi";
import type { Provider } from "../../../lib/api";
import { Button } from "../../../ui/Button";
import { FieldRow } from "../../../ui/FieldRow";
import { Section } from "../../../ui/Section";
import { TextField } from "../../../ui/TextField";
import { saving } from "../../../ui/toastStore";

const text = (n: number | null) => (n === null ? "" : String(n));
const num = (s: string) => (s.trim() === "" ? null : Number(s));

/** What this service costs per million tokens; the 用量 page works cost out from it. */
export function PricePanel({ p }: { p: Provider }) {
  const t = useT();
  const [input, setInput] = useState("");
  const [output, setOutput] = useState("");
  useEffect(() => {
    let live = true;
    activityApi
      .prices()
      .then((all) => {
        const mine = all.find((x) => x.provider_id === p.id);
        if (!live || !mine) return;
        setInput(text(mine.price_in));
        setOutput(text(mine.price_out));
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [p.id]);
  const bad = [input, output].some((s) => s.trim() !== "" && !(Number(s) >= 0));
  return (
    <Section
      title={t("models.price.title")}
      label={t("models.price.title")}
      hint={t("models.price.help")}
    >
      <form
        className="price-form"
        onSubmit={(e) => {
          e.preventDefault();
          void saving(
            () => activityApi.setPrice(p.id, num(input), num(output)),
            t("models.price.saved", { name: p.name }),
          );
        }}
      >
        <FieldRow label={t("models.price.input")}>
          <TextField
            aria-label={t("models.price.input")}
            inputMode="decimal"
            value={input}
            onChange={(e) => setInput(e.target.value)}
          />
        </FieldRow>
        <FieldRow label={t("models.price.output")}>
          <TextField
            aria-label={t("models.price.output")}
            inputMode="decimal"
            value={output}
            onChange={(e) => setOutput(e.target.value)}
          />
        </FieldRow>
        <FieldRow label="">
          <Button type="submit" size="sm" disabled={bad}>
            {t("models.price.save")}
          </Button>
        </FieldRow>
      </form>
    </Section>
  );
}
