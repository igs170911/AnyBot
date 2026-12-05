import type { Bot } from "../../lib/api";
import { useRoute } from "../../lib/router";
import { FlowsPage } from "./FlowsPage";

/** `#/automation[/<id>]`: the workflow canvas, opened at the workflow in the address. */
export function FlowsRoute({ bots }: { bots: Bot[] }) {
  const route = useRoute();
  return (
    <FlowsPage
      bots={bots}
      flowId={route.page === "chat" ? route.flow : undefined}
    />
  );
}
