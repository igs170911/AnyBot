import { Position } from "@xyflow/react";
import { describe, expect, it } from "vitest";
import {
  nodeSize,
  placeFlow,
  type Route,
  smoothPath,
  textWidth,
  turnFor,
} from "./flowLayout";
import { parseFlow } from "./flowParse";

describe("turnFor", () => {
  const dirOf = (code: string, room: number) => {
    const flow = parseFlow(code);
    if (!flow) throw new Error("parse");
    return turnFor(flow, room).dir;
  };
  it("runs_a_long_sideways_flow_downwards_where_there_is_no_room", () => {
    const long =
      "graph LR\nA[量用電] --> B[比報價] --> C[申請補助] --> D[安裝]";
    expect(dirOf(long, 340)).toBe("TB");
    expect(dirOf(long, 2000)).toBe("LR");
    expect(dirOf("graph LR\nA --> B", 340)).toBe("LR");
    expect(dirOf(long.replace("LR", "RL"), 340)).toBe("BT");
  });
});

describe("routes", () => {
  it("keeps_the_words_of_a_line_off_the_boxes_it_passes", () => {
    const flow = parseFlow(
      "graph TD\nC -->|有| D[先申請]\nD --> E\nC -->|沒有| E",
    );
    if (!flow) throw new Error("parse");
    const p = placeFlow(flow);
    for (const e of p.edges) {
      const words = (e.data as Route).words;
      if (!words) continue;
      for (const n of p.nodes) {
        const { x, y } = n.position;
        const inside =
          words.x > x &&
          words.x < x + (n.width ?? 0) &&
          words.y > y &&
          words.y < y + (n.height ?? 0);
        expect(inside).toBe(false);
      }
    }
  });
  it("draws_a_line_through_its_bends", () => {
    const at = (x: number, y: number) => ({ x, y });
    expect(smoothPath([at(0, 0), at(0, 9)])).toBe("M0,0 L0,9");
    expect(smoothPath([at(0, 0), at(4, 4), at(8, 0), at(8, 8)])).toBe(
      "M0,0 Q4,4 6,2 Q8,0 8,4 L8,8",
    );
    expect(smoothPath([])).toBe("");
  });
});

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
