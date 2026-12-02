import "../../../ui/page.css";
import { CircleDollarSign } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../../i18n";
import { activityApi } from "../../../lib/activityApi";
import type { Provider } from "../../../lib/api";
import { Button } from "../../../ui/Button";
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
    <section className="sec" aria-label={t("models.price.title")}>
      <div className="sec-h">
        <h3>
          <CircleDollarSign size={15} />
          {t("models.price.title")}
        </h3>
      </div>
      <p className="sub">{t("models.price.help")}</p>
      <form
        className="price-row"
        onSubmit={(e) => {
          e.preventDefault();
          void saving(
            () => activityApi.setPrice(p.id, num(input), num(output)),
            t("models.price.saved", { name: p.name }),
          );
        }}
      >
        <label>
          {t("models.price.input")}
          <input
            className="pg-field"
            inputMode="decimal"
            value={input}
            onChange={(e) => setInput(e.target.value)}
          />
        </label>
        <label>
          {t("models.price.output")}
          <input
            className="pg-field"
            inputMode="decimal"
            value={output}
            onChange={(e) => setOutput(e.target.value)}
          />
        </label>
        <Button type="submit" size="sm" disabled={bad}>
          {t("models.price.save")}
        </Button>
      </form>
    </section>
  );
}
