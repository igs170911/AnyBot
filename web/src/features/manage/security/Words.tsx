/** The 24 recovery words in a numbered grid. */
export function Words({ words }: { words: string[] }) {
  const numbered = words.map((w, i) => ({ n: i + 1, w }));
  return (
    <ol className="recovery-words" aria-label="還原金鑰">
      {numbered.map(({ n, w }) => (
        <li key={n}>
          <i>{n}</i>
          <code>{w}</code>
        </li>
      ))}
    </ol>
  );
}
