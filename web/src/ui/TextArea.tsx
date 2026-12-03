import { type TextareaHTMLAttributes, useId } from "react";
import "./form.css";

/** Several lines of text, looking like TextField. */
export function TextArea({
  error,
  className,
  ...rest
}: TextareaHTMLAttributes<HTMLTextAreaElement> & { error?: string }) {
  const id = useId();
  return (
    <span className="ui-field">
      <textarea
        className={`ui-input ui-area${className ? ` ${className}` : ""}`}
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
