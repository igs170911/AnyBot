import { useT } from "../../../i18n";
import { CodeBlock } from "../CodeBlock";

/** The source and a short reason, when a block could not be drawn. */
export function DiagramFailed(props: {
  code: string;
  lang: string;
  why?: string;
}) {
  const t = useT();
  const why = props.why?.split("\n")[0]?.slice(0, 160);
  return (
    <div className="md-mermaid-failed">
      <CodeBlock code={props.code} lang={props.lang} />
      <p className="md-note">
        {why ? t("ui.md.diagramFailedWhy", { why }) : t("ui.md.mermaidFailed")}
      </p>
    </div>
  );
}
