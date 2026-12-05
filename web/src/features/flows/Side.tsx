import type { Bot, Provider } from "../../lib/api";
import type { Graph } from "../../lib/api/flows";
import { duplicate, patchCard, patchNote, removeIds } from "./graphEdit";
import { Inspector } from "./Inspector";
import { NoteSide } from "./NoteSide";
import type { Selection } from "./pointer";

/** The right panel: the selected card's settings or the selected note's colour and words. */
export function Side({
  flowId,
  graph,
  edit,
  sel,
  select,
  bots,
  providers,
}: {
  flowId: number;
  graph: Graph;
  edit: (g: Graph) => void;
  sel: Selection;
  select: (s: Selection) => void;
  bots: Bot[];
  providers: Provider[];
}) {
  const close = () => select(null);
  const remove = (id: number) => {
    select(null);
    edit(removeIds(graph, [id]));
  };
  if (sel?.kind === "card") {
    const node = graph.nodes.find((n) => n.id === sel.id);
    if (!node) return null;
    return (
      <Inspector
        flowId={flowId}
        node={node}
        bots={bots}
        providers={providers}
        patch={(p) => edit(patchCard(graph, node.id, p))}
        duplicate={() => {
          const r = duplicate(graph, node.id);
          if (!r) return;
          edit(r.graph);
          select({ kind: "card", id: r.id });
        }}
        remove={() => remove(node.id)}
        close={close}
      />
    );
  }
  if (sel?.kind === "note") {
    const note = graph.notes.find((n) => n.id === sel.id);
    if (!note) return null;
    return (
      <NoteSide
        note={note}
        patch={(p) => edit(patchNote(graph, note.id, p))}
        remove={() => remove(note.id)}
        close={close}
      />
    );
  }
  return null;
}
