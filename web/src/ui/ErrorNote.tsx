import { useT } from "../i18n";
import { Button } from "./Button";
import "./parts.css";

/** A failed load: one line on the error background, and 「重試」 when there is a way to retry. */
export function ErrorNote({
  text,
  retry,
}: {
  text: string;
  retry?: () => void;
}) {
  const t = useT();
  return (
    <div className="ui-error-note" role="alert">
      <span>{text}</span>
      {retry ? (
        <Button variant="ghost" size="sm" onClick={retry}>
          {t("common.retry")}
        </Button>
      ) : null}
    </div>
  );
}
