import { type InputHTMLAttributes, useId } from "react";
import "./form.css";

/** One line of text: 36px high, `--r1` corners, and the error (if any) on the line below. */
export function TextField({
  error,
  className,
  ...rest
}: InputHTMLAttributes<HTMLInputElement> & { error?: string }) {
  const id = useId();
  return (
    <span className="ui-field">
      <input
        className={`ui-input${className ? ` ${className}` : ""}`}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? id : undefined}
        {...rest}
      />
      {error ? (
        <span id={id} className="ui-field-error">
          {error}
        </span>
      ) : null}
    </span>
  );
}
