import { describe, expect, it } from "vitest";
import { diagramKind, mermaidHead } from "./kind";

describe("diagramKind", () => {
  it("picks_the_viewer_from_the_language_and_the_first_line", () => {
    expect(diagramKind("markmap", "# a")).toBe("mindmap");
    expect(diagramKind("chart", "{}")).toBe("chart");
    expect(diagramKind("echarts", "{}")).toBe("chart");
    expect(diagramKind("mermaid", "mindmap\n  root")).toBe("mindmap");
    expect(diagramKind("mermaid", "graph TD\nA-->B")).toBe("flow");
    expect(diagramKind("mermaid", "flowchart LR\nA-->B")).toBe("flow");
    expect(diagramKind("mermaid", 'pie\n"a": 1')).toBe("chart");
    expect(diagramKind("mermaid", "xychart-beta\nbar [1]")).toBe("chart");
    expect(diagramKind("mermaid", "sequenceDiagram\nA->>B: hi")).toBe(
      "mermaid",
    );
    expect(diagramKind("python", "print(1)")).toBeNull();
    expect(diagramKind(undefined, "x")).toBeNull();
  });

  it("skips_front_matter_and_comments", () => {
    expect(mermaidHead("---\ntitle: x\n---\n%% note\n\ngraph LR")).toBe(
      "graph LR",
    );
    expect(mermaidHead("")).toBe("");
  });
});
