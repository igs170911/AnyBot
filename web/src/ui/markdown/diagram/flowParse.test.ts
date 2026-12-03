import { describe, expect, it } from "vitest";
import { parseFlow, statements } from "./flowParse";

describe("parseFlow", () => {
  it("reads_nodes_shapes_and_direction", () => {
    const f = parseFlow(
      "graph LR\n  A[提問] --> B{選語言}\n  B --> C(Python)\n  B --> D((Rust))",
    );
    expect(f?.dir).toBe("LR");
    expect(f?.nodes).toEqual([
      { id: "A", label: "提問", shape: "rect" },
      { id: "B", label: "選語言", shape: "diamond" },
      { id: "C", label: "Python", shape: "round" },
      { id: "D", label: "Rust", shape: "circle" },
    ]);
    expect(f?.edges.map((e) => `${e.from}>${e.to}`)).toEqual([
      "A>B",
      "B>C",
      "B>D",
    ]);
  });

  it("reads_every_edge_form", () => {
    const f = parseFlow(`flowchart TD
  A -->|是| B
  A --- C
  A -.-> D
  A ==> E
  A -- 文字 --> F
  A -. 虛 .-> G
  A == 粗 ==> H
  A <--> I
  A --o J
  A --x K`);
    const by = (to: string) => f?.edges.find((e) => e.to === to);
    expect(by("B")).toMatchObject({ label: "是", line: "solid", head: true });
    expect(by("C")).toMatchObject({ label: "", head: false });
    expect(by("D")).toMatchObject({ line: "dotted", head: true });
    expect(by("E")).toMatchObject({ line: "thick", head: true });
    expect(by("F")).toMatchObject({ label: "文字", line: "solid", head: true });
    expect(by("G")).toMatchObject({ label: "虛", line: "dotted", head: true });
    expect(by("H")).toMatchObject({ label: "粗", line: "thick", head: true });
    expect(by("I")).toMatchObject({ head: true, tail: true });
    expect(by("J")).toMatchObject({ head: true });
    expect(by("K")).toMatchObject({ head: true });
  });

  it("reads_chains_groups_and_the_other_shapes", () => {
    const f = parseFlow(
      'flowchart TB\nA([開始]) --> B[[子程序]] & C[(資料庫)] --> D{{六角}}\nE[/斜/] --> F[\\"引號 <br/> 兩行"\\]\nG>旗子] --> H:::warn\nclassDef warn fill:#f00\nstyle A fill:#fff',
    );
    expect(f?.nodes.map((n) => n.shape)).toEqual([
      "stadium",
      "subroutine",
      "cylinder",
      "hexagon",
      "slant",
      "slant",
      "slant",
      "rect",
    ]);
    expect(f?.nodes.find((n) => n.id === "F")?.label).toBe("引號 \n 兩行");
    expect(f?.edges.map((e) => `${e.from}>${e.to}`)).toEqual([
      "A>B",
      "A>C",
      "B>D",
      "C>D",
      "E>F",
      "G>H",
    ]);
  });

  it("keeps_the_label_from_where_a_node_was_defined", () => {
    const f = parseFlow("graph TD\nA[甲] --> B\nB --> A\nB[乙]");
    expect(f?.nodes).toEqual([
      { id: "A", label: "甲", shape: "rect" },
      { id: "B", label: "乙", shape: "rect" },
    ]);
  });

  it("defaults_to_top_down_and_splits_on_semicolons", () => {
    const f = parseFlow("graph\nA-->B; B-->C;");
    expect(f?.dir).toBe("TB");
    expect(f?.edges).toHaveLength(2);
    expect(statements('A["x;y"]-->B; C')).toEqual(['A["x;y"]-->B', "C"]);
  });

  it("gives_up_on_what_it_does_not_know", () => {
    expect(parseFlow("graph TD\nsubgraph one\nA-->B\nend")).toBeNull();
    expect(parseFlow("graph XY\nA-->B")).toBeNull();
    expect(parseFlow("sequenceDiagram\nA->>B: hi")).toBeNull();
    expect(parseFlow("graph TD\nA@{ shape: rect }")).toBeNull();
    expect(parseFlow("graph TD\nA --> ")).toBeNull();
    expect(parseFlow("graph TD\nA ~~~ B")).toBeNull();
    expect(parseFlow("graph TD")).toBeNull();
    expect(parseFlow('graph TD\nA["open')).toBeNull();
  });
});
