import { useState } from "react";
import { useT } from "../i18n";
import { Button } from "./Button";
import { DesignFiles } from "./DesignFiles";
import { FileLinkCard } from "./files/FileLinkCard";
import { KindIcon, Ticks } from "./files/fileBits";
import { FilePreview } from "./files/LazyFilePreview";
import { Table as FileTable } from "./files/Table";
import { TickButton } from "./files/ViewsPopover";
import { Workbook } from "./files/Workbook";
import { Mention, MentionText } from "./Mention";
import { CodeBlock } from "./markdown/CodeBlock";
import { Diagram } from "./markdown/diagram/Diagram";
import { DiagramFailed } from "./markdown/diagram/Failed";
import { DiagramFrame } from "./markdown/diagram/Frame";
import { Image, Lightbox } from "./markdown/Image";
import { Linkify, SafeLink } from "./markdown/Linkify";
import { Markdown } from "./markdown/Markdown";
import { Table, Th } from "./markdown/Table";
import { kitSample } from "./markdown/widget/kit/sample";
import { Widget } from "./markdown/widget/Widget";
import { WidgetDrawing } from "./markdown/widget/WidgetDrawing";
import { McpAppFrame } from "./mcpApp/McpAppFrame";
import { SAMPLE_PAGE, sampleCall } from "./mcpApp/sample";
import { UiSurfaceView } from "./UiSurfaceView";

const SAMPLE_SURFACE = {
  schema_version: 1 as const,
  surface_id: "design-sample",
  revision: 1,
  title: "Comparison",
  fallback_text: "A vs B",
  root: "root",
  nodes: [
    { id: "root", type: "stack" as const, children: ["stat1"] },
    {
      id: "stat1",
      type: "stat" as const,
      props: { label: "Plan A", value: "$120" },
    },
  ],
};

const PICTURE = "/icon-192.png";
const WIDGET =
  '<div style="padding:var(--s2)"><button id="b" style="padding:var(--s1) var(--s2);border:1px solid var(--line);border-radius:var(--r1);background:var(--card);color:var(--ink)" onclick="document.getElementById(\'o\').textContent=\'B\'">A / B</button> <b id="o" style="color:var(--acc)">A</b></div>';
const MINDMAP = "# Sample\n## One\n## Two\n### Deeper";
const SAMPLE_FILE = {
  name: "sample.md",
  mime: "text/markdown",
  kind: "text",
  bytes: 24,
  viewUrl: "data:text/markdown,%23%20Sample%0A%0AHello.",
  downloadUrl: "data:text/markdown,%23%20Sample",
};

/** The `#/design` samples of the rich-text parts (Markdown and diagrams) and of the file parts. */
export function DesignRich() {
  const t = useT();
  const [light, setLight] = useState(false);
  const [preview, setPreview] = useState(false);
  return (
    <>
      <section className="ds-card ds-wide">
        <h2>{t("ui.design.mdTitle")}</h2>
        <Markdown text={t("ui.design.mdSample")} />
        <h2>{t("ui.design.mdPieces")}</h2>
        <CodeBlock code={"fn main() {}"} lang="rust" />
        <Table>
          <thead>
            <tr>
              <Th>A</Th>
              <Th>B</Th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <td>1</td>
              <td>2</td>
            </tr>
            <tr>
              <td>3</td>
              <td>4</td>
            </tr>
          </tbody>
        </Table>
        <p>
          <Linkify text="https://example.com/a" />{" "}
          <SafeLink href="https://example.com">example</SafeLink>
        </p>
        <h2>{t("ui.design.mention")}</h2>
        <p>
          <Mention bot={{ id: 1, name: "AnyBot", gone: false }}>
            @AnyBot
          </Mention>{" "}
          <Mention bot={{ id: 2, name: "Old", gone: true }}>@Old</Mention>
        </p>
        <p>
          <MentionText text="@AnyBot" />
        </p>
        <h2>{t("ui.design.mdImage")}</h2>
        <Image src={PICTURE} alt="sample" />
        <div className="ds-row">
          <Button onClick={() => setLight(true)}>
            {t("ui.design.mdLightbox")}
          </Button>
        </div>
        {light ? (
          <Lightbox
            srcs={[PICTURE]}
            index={0}
            onIndex={() => undefined}
            onClose={() => setLight(false)}
          />
        ) : null}
      </section>
      <section className="ds-card ds-wide">
        <h2>{t("ui.design.mdDiagram")}</h2>
        <Diagram kind="mindmap" code={MINDMAP} lang="markmap" />
        <h2>{t("ui.design.mdFailed")}</h2>
        <DiagramFailed
          code="a --> b"
          lang="mermaid"
          why={t("ui.design.mdFailedWhy")}
        />
        <h2>{t("ui.design.mdFrame")}</h2>
        <DiagramFrame kind="flow" code="a --> b" lang="mermaid">
          {() => <p>{t("ui.design.mdFrameBody")}</p>}
        </DiagramFrame>
        <h2>{t("ui.design.mdWidget")}</h2>
        <Widget code={WIDGET} />
        <WidgetDrawing />
        <h2>{t("mcpApp.sample")}</h2>
        <McpAppFrame
          call={sampleCall(t("mcpApp.sample"))}
          load={() => Promise.resolve(SAMPLE_PAGE)}
        />
        <h2>{t("ui.design.mdKit")}</h2>
        <Widget
          code={kitSample({
            fans: t("ui.design.kitFans"),
            posts: t("ui.design.kitPosts"),
            reach: t("ui.design.kitReach"),
            days: t("ui.design.kitDays"),
            goal: t("ui.design.kitGoal"),
            steps: [
              t("ui.design.kitStep1"),
              t("ui.design.kitStep2"),
              t("ui.design.kitStep3"),
            ],
            pick: t("ui.design.kitPick"),
            v1: t("ui.design.kitV1"),
            v2: t("ui.design.kitV2"),
            v1Body: t("ui.design.kitV1Body"),
            v2Body: t("ui.design.kitV2Body"),
            use: t("ui.design.kitUse"),
            done: t("ui.design.kitDone"),
          })}
        />
      </section>
      <section className="ds-card ds-wide">
        <h2>{t("ui.design.filesTitle")}</h2>
        <div className="ds-row">
          <KindIcon kind="image" />
          <KindIcon kind="table" />
          <Ticks viewed={false} />
          <Ticks viewed />
          <TickButton id="sample" viewed={false} />
          <FileLinkCard id="sample">{t("ui.design.filesLink")}</FileLinkCard>
          <Button onClick={() => setPreview(true)}>
            {t("ui.design.filesPreview")}
          </Button>
        </div>
        {preview ? (
          <FilePreview file={SAMPLE_FILE} onClose={() => setPreview(false)} />
        ) : null}
        <h2>{t("ui.design.filesTable")}</h2>
        <FileTable
          rows={[
            ["A", "B"],
            ["1", "2"],
          ]}
        />
        <h2>{t("ui.design.filesSheet")}</h2>
        <Workbook url="/design-sample.xlsx" />
        <h2>{t("ui.design.filesMore")}</h2>
        <DesignFiles />
        <UiSurfaceView spec={SAMPLE_SURFACE} />
      </section>
    </>
  );
}
