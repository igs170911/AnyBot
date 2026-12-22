import { Activity } from "react";
import { useRoute } from "../../lib/router";
import { MemoryPage } from "./MemoryPage";
import { MapPage } from "./map/MapPage";
import { NotePage } from "./NotePage";

/** `#/memory` is the list, `#/memory/<id>` one note, `#/memory/map[/<ids>]` the map. */
export function MemoryRoute() {
  const route = useRoute();
  const id = route.page === "chat" ? route.note : undefined;
  const map = route.page === "chat" ? route.memoryMap : undefined;
  return (
    <>
      <Activity mode={map || id !== undefined ? "hidden" : "visible"}>
        <MemoryPage bot={route.page === "chat" ? route.memoryBot : undefined} />
      </Activity>
      {map ? (
        <MapPage key={map.join()} lit={map} />
      ) : id !== undefined ? (
        <NotePage id={id} key={id} />
      ) : null}
    </>
  );
}
