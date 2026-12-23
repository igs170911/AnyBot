import type { ComponentProps } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { matchBots } from "../../lib/botFilter";
import { botHref } from "../../lib/botHref";
import { Segmented } from "../../ui/Segmented";
import { BotRow } from "./BotRow";
import { FoundThreads, hitHref } from "./FoundThreads";
import { byActivity } from "./railState";
import type { Found } from "./useFound";

/** Where Enter in the search box goes: the first Bot that matches, else the first conversation. */
export function firstFound(bots: Bot[], q: string, found: Found) {
  if (q.trim() === "") return null;
  const bot = byActivity(matchBots(bots, q))[0];
  const hit = found.q === q.trim() ? found.hits?.[0] : undefined;
  return bot ? botHref(bot) : hit ? hitHref(hit) : null;
}

/** What the rail shows while something is typed in its search box: Bots, then conversations. */
export function RailFound({
  q,
  found,
  everywhere,
  setEverywhere,
  done,
  ...rows
}: Omit<ComponentProps<typeof BotRow>, "bot" | "done"> & {
  q: string;
  found: Found;
  /** Conversations of every Bot, not only of the one that is open. */
  everywhere: boolean;
  setEverywhere: (v: boolean) => void;
  done: () => void;
}) {
  const t = useT();
  const bots = byActivity(matchBots(rows.bots, q));
  return (
    <>
      <ul>
        {bots.map((b) => (
          <BotRow key={b.id} bot={b} {...rows} done={done} />
        ))}
      </ul>
      {rows.current !== undefined ? (
        <Segmented<"bot" | "all">
          label={t("shell.find.scope")}
          value={everywhere ? "all" : "bot"}
          options={[
            { value: "bot", label: t("shell.find.thisBot") },
            { value: "all", label: t("shell.find.allBots") },
          ]}
          onChange={(v) => setEverywhere(v === "all")}
        />
      ) : null}
      <FoundThreads
        found={found}
        bots={rows.bots}
        others={bots.length > 0}
        done={done}
      />
    </>
  );
}
