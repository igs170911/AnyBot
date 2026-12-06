import { t, useT } from "../i18n";
import "./recoveryWords.css";

/** The 24 recovery words in a numbered grid (安全頁 and the last first-run step). */
export function RecoveryWords({ words }: { words: string[] }) {
  useT();
  const numbered = words.map((w, i) => ({ n: i + 1, w }));
  return (
    <ol
      className="recovery-words"
      aria-label={t("security.recovery.wordsAria")}
    >
      {numbered.map(({ n, w }) => (
        <li key={n}>
          <i>{n}</i>
          <code>{w}</code>
        </li>
      ))}
    </ol>
  );
}
