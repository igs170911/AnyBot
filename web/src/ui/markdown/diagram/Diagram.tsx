/** Picks the viewer for a drawn block and loads its library only when one appears. */
import {
  Component,
  type ComponentType,
  lazy,
  type ReactNode,
  Suspense,
} from "react";
import { useT } from "../../../i18n";
import { DiagramFailed } from "./Failed";
import type { DiagramKind } from "./kind";

type View = ComponentType<{ code: string; lang: string }>;

const VIEWS: Record<DiagramKind, View> = {
  mindmap: lazy(() => import("./MindMap")),
  flow: lazy(() => import("./FlowChart")),
  chart: lazy(() => import("./EChart")),
  mermaid: lazy(() => import("../Mermaid")),
};

/** A viewer that fails to load or throws shows the source, never a broken message. */
class Guard extends Component<
  { code: string; lang: string; children: ReactNode },
  { why?: string }
> {
  state: { why?: string } = {};
  static getDerivedStateFromError(e: unknown) {
    return { why: e instanceof Error ? e.message : String(e) };
  }
  render() {
    if (this.state.why !== undefined)
      return (
        <DiagramFailed
          code={this.props.code}
          lang={this.props.lang}
          why={this.state.why}
        />
      );
    return this.props.children;
  }
}

function Waiting() {
  const t = useT();
  return <p className="md-note">{t("ui.md.mermaidLoading")}</p>;
}

export function Diagram(props: {
  kind: DiagramKind;
  code: string;
  lang: string;
}) {
  const View = VIEWS[props.kind];
  return (
    <Guard code={props.code} lang={props.lang}>
      <Suspense fallback={<Waiting />}>
        <View code={props.code} lang={props.lang} />
      </Suspense>
    </Guard>
  );
}
