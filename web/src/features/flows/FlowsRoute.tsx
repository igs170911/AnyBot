import type { Bot } from "../../lib/api";
import { useRoute } from "../../lib/router";
import type { ChatSlot } from "./ChatBeside";
import { FlowsPage } from "./FlowsPage";

/** `#/automation[/<id>[/chat/<bot>/<thread>]]`: the workflow canvas, opened at the workflow in the address, a conversation beside it. */
export function FlowsRoute({ bots, chat }: { bots: Bot[]; chat?: ChatSlot }) {
  const route = useRoute();
  return (
    <FlowsPage
      bots={bots}
      flowId={route.page === "chat" ? route.flow : undefined}
      beside={route.page === "chat" ? route.beside : undefined}
      chat={chat}
    />
  );
}
