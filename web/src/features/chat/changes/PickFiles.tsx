import { Checkbox } from "../../../ui/Checkbox";

/** A list of files to tick. */
export function PickFiles(props: {
  label: string;
  files: string[];
  picked: string[];
  onChange: (picked: string[]) => void;
}) {
  const { label, files, picked, onChange } = props;
  return (
    <ul className="pick-files" aria-label={label}>
      {files.map((path) => (
        <li key={path}>
          <Checkbox
            label={path}
            checked={picked.includes(path)}
            onChange={(on) =>
              onChange(
                on ? [...picked, path] : picked.filter((p) => p !== path),
              )
            }
          />
          <span>{path}</span>
        </li>
      ))}
    </ul>
  );
}
