import { useRoute } from "../../lib/router";
import { MemoryPage } from "./MemoryPage";
import { NotePage } from "./NotePage";

/** `#/memory` is the list, `#/memory/<id>` one note. */
export function MemoryRoute() {
  const route = useRoute();
  const id = route.page === "chat" ? route.note : undefined;
  return id === undefined ? (
    <MemoryPage bot={route.page === "chat" ? route.memoryBot : undefined} />
  ) : (
    <NotePage id={id} key={id} />
  );
}
