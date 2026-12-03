import { Position } from "@xyflow/react";
import { describe, expect, it } from "vitest";
import { nodeSize, placeFlow, textWidth } from "./flowLayout";
import { parseFlow } from "./flowParse";

describe("placeFlow", () => {
  it("lays_out_top_down_with_handles_below_and_above", () => {
    const flow = parseFlow("graph TD\nA[提問] -->|好| B{選語言}\nB -.- C");
    if (!flow) throw new Error("parse");
    const p = placeFlow(flow);
    const [a, b, c] = p.nodes;
    expect(a?.position.y).toBeLessThan(b?.position.y ?? 0);
    expect(b?.position.y).toBeLessThan(c?.position.y ?? 0);
    expect(a?.sourcePosition).toBe(Position.Bottom);
    expect(a?.targetPosition).toBe(Position.Top);
    expect(a?.draggable).toBe(false);
    expect(p.edges[0]).toMatchObject({
      source: "A",
      target: "B",
      label: "好",
      className: "flow-edge solid",
    });
    expect(p.edges[0]?.markerEnd).toBeTruthy();
    expect(p.edges[1]).toMatchObject({ className: "flow-edge dotted" });
    expect(p.edges[1]?.markerEnd).toBeUndefined();
    expect(p.width).toBeGreaterThan(0);
    expect(p.height).toBeGreaterThan(p.width);
  });

  it("lays_out_left_to_right", () => {
    const flow = parseFlow("graph LR\nA <==> B");
    if (!flow) throw new Error("parse");
    const p = placeFlow(flow);
    expect(p.nodes[0]?.position.x).toBeLessThan(p.nodes[1]?.position.x ?? 0);
    expect(p.nodes[0]?.sourcePosition).toBe(Position.Right);
    expect(p.edges[0]?.markerStart).toBeTruthy();
    expect(p.edges[0]?.className).toBe("flow-edge thick");
  });

  it("sizes_boxes_for_their_words_and_shape", () => {
    expect(textWidth("中文")).toBe(28);
    expect(textWidth("ab")).toBeCloseTo(15.2);
    const [w, h] = nodeSize("一個很長的標籤文字", "rect");
    expect(w).toBeGreaterThan(150);
    expect(h).toBe(40);
    expect(nodeSize("兩\n行", "rect")[1]).toBe(60);
    const [cw, ch] = nodeSize("圓", "circle");
    expect(cw).toBe(ch);
    const [dw, dh] = nodeSize("判斷", "diamond");
    expect(dw).toBeGreaterThan(dh);
    expect(nodeSize("x", "hexagon")[0]).toBe(72);
  });
});
