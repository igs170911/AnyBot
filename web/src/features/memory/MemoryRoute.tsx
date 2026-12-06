import { useRoute } from "../../lib/router";
import { MemoryPage } from "./MemoryPage";
import { MapPage } from "./map/MapPage";
import { NotePage } from "./NotePage";

/** `#/memory` is the list, `#/memory/<id>` one note, `#/memory/map[/<ids>]` the map. */
export function MemoryRoute() {
  const route = useRoute();
  const id = route.page === "chat" ? route.note : undefined;
  if (route.page === "chat" && route.memoryMap)
    return <MapPage lit={route.memoryMap} />;
  return id === undefined ? (
    <MemoryPage bot={route.page === "chat" ? route.memoryBot : undefined} />
  ) : (
    <NotePage id={id} key={id} />
  );
}
