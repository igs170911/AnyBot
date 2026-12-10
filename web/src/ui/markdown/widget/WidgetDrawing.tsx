/** The quiet line shown while a widget fence is still being written. */
import { useT } from "../../../i18n";

export function WidgetDrawing() {
  const t = useT();
  return <p className="md-note">{t("ui.md.widgetDrawing")}</p>;
}
