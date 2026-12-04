import { type ComponentProps, lazy, Suspense } from "react";
import type { FilePreview as Eager } from "./FilePreview";

const Loaded = lazy(() =>
  import("./FilePreview").then((m) => ({ default: m.FilePreview })),
);

/**
 * The file preview, loaded the first time one opens: it brings the PDF,
 * Office, notebook and diagram viewers, which most pages never need.
 */
export function FilePreview(props: ComponentProps<typeof Eager>) {
  return (
    <Suspense fallback={null}>
      <Loaded {...props} />
    </Suspense>
  );
}
