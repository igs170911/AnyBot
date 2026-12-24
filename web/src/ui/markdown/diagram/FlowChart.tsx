/** A flowchart drawn by React Flow with a dagre layout: a viewer, not an editor. */
import {
  Background,
  BackgroundVariant,
  BaseEdge,
  type EdgeProps,
  Handle,
  MiniMap,
  type NodeProps,
  Position,
  ReactFlow,
  type ReactFlowInstance,
  useReactFlow,
  useStore,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import { useEffect, useMemo, useRef } from "react";
import Mermaid from "../Mermaid";
import { DiagramFrame } from "./Frame";
import {
  type FlowNodeType,
  placeFlow,
  type Route,
  smoothPath,
  turnFor,
} from "./flowLayout";
import { parseFlow } from "./flowParse";
import { canvasHeight, isPhone } from "./size";

function FlowNodeView(props: NodeProps<FlowNodeType>) {
  const { data, sourcePosition, targetPosition } = props;
  return (
    <div className={`flow-node ${data.shape}`}>
      <Handle
        type="target"
        position={targetPosition ?? Position.Top}
        isConnectable={false}
      />
      {data.shape === "diamond" ? (
        <svg
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          aria-hidden="true"
        >
          <polygon
            points="50,1 99,50 50,99 1,50"
            vectorEffect="non-scaling-stroke"
          />
        </svg>
      ) : null}
      <span>{data.label}</span>
      <Handle
        type="source"
        position={sourcePosition ?? Position.Bottom}
        isConnectable={false}
      />
    </div>
  );
}

function FlowEdgeView(props: EdgeProps) {
  const { sourceX, sourceY, targetX, targetY, data, label } = props;
  const { bends, words, ends } = data as Route;
  const path = smoothPath([
    ends?.[0] ?? { x: sourceX, y: sourceY },
    ...bends,
    ends?.[1] ?? { x: targetX, y: targetY },
  ]);
  return (
    <BaseEdge
      path={path}
      label={label}
      labelX={words?.x}
      labelY={words?.y}
      labelBgPadding={[4, 2]}
      markerStart={props.markerStart}
      markerEnd={props.markerEnd}
    />
  );
}

const EDGE_TYPES = { route: FlowEdgeView };

const FIT = { padding: 0.12, maxZoom: 1.2 };

/** Fits the chart again after entering or leaving full screen, or a width change. */
function Refit(props: { full: boolean }) {
  const rf = useReactFlow();
  const width = useStore((s) => s.width);
  const { full } = props;
  useEffect(() => {
    // hidden (source view): nothing to fit until it is shown again
    if (!width) return;
    const id = window.setTimeout(
      () => void rf.fitView({ ...FIT, maxZoom: full ? 2 : FIT.maxZoom }),
      60,
    );
    return () => window.clearTimeout(id);
  }, [full, rf, width]);
  return null;
}

const NODE_TYPES = { flow: FlowNodeView };

/** The chat column is about this wide on a desktop. */
const COLUMN = 680;
const PHONE_COLUMN = 340;

/** Boxes a person can still take in at once; more than this get a small map to find the way. */
export const MAP_AFTER = 12;

/** A mermaid flowchart; what the parser does not know goes to mermaid. */
export default function FlowChart(props: { code: string; lang: string }) {
  const { code, lang } = props;
  const placed = useMemo(() => {
    const flow = parseFlow(code);
    if (!flow) return null;
    return placeFlow(isPhone() ? turnFor(flow, PHONE_COLUMN) : flow);
  }, [code]);
  const view = useRef<ReactFlowInstance<FlowNodeType> | null>(null);
  if (!placed) return <Mermaid code={code} />;
  const scale = Math.min(
    1.2,
    (isPhone() ? PHONE_COLUMN : COLUMN) / Math.max(placed.width, 1),
  );
  return (
    <DiagramFrame
      kind="flow"
      code={code}
      lang={lang}
      height={canvasHeight(placed.height * scale + 40, 200)}
      tools={{
        zoomIn: () => void view.current?.zoomIn(),
        zoomOut: () => void view.current?.zoomOut(),
        fit: () => void view.current?.fitView(FIT),
      }}
    >
      {(full) => (
        <ReactFlow<FlowNodeType>
          nodes={placed.nodes}
          edges={placed.edges}
          nodeTypes={NODE_TYPES}
          edgeTypes={EDGE_TYPES}
          onInit={(rf) => {
            view.current = rf;
          }}
          fitView
          fitViewOptions={FIT}
          minZoom={0.2}
          maxZoom={3}
          nodesDraggable={false}
          nodesConnectable={false}
          elementsSelectable={false}
          edgesFocusable={false}
          nodesFocusable={false}
          zoomOnScroll={full}
          preventScrolling={full}
          zoomOnDoubleClick={false}
          proOptions={{ hideAttribution: true }}
        >
          {full ? (
            <Background variant={BackgroundVariant.Dots} gap={20} size={1} />
          ) : null}
          {placed.nodes.length > MAP_AFTER ? (
            <MiniMap pannable zoomable />
          ) : null}
          <Refit full={full} />
        </ReactFlow>
      )}
    </DiagramFrame>
  );
}
