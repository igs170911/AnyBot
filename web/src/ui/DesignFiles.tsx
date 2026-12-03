import { DocxView } from "./files/DocxView";
import type { Previewable } from "./files/FilePreview";
import { MediaView } from "./files/MediaView";
import { NotebookView } from "./files/NotebookView";
import { OfficeView } from "./files/OfficeView";
import { PdfView } from "./files/PdfView";
import { SvgView } from "./files/SvgView";
import { ZipView } from "./files/ZipView";

const SVG =
  "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='120' height='60'%3E%3Crect width='120' height='60' rx='8' fill='%23e8f0fe'/%3E%3C/svg%3E";

const sample = (name: string, mime: string, url: string): Previewable => ({
  name,
  mime,
  kind: "other",
  bytes: 1,
  viewUrl: url,
  downloadUrl: url,
});

/** The `#/design` samples of the file viewers: SVG as a picture, sound, film and Word. */
export function DesignFiles() {
  return (
    <>
      <SvgView f={sample("sample.svg", "image/svg+xml", SVG)} />
      <DocxView url="/design-sample.docx" />
      <PdfView url="/design-sample.pdf" />
      <OfficeView url="/design-sample.pptx" />
      <ZipView url="/design-sample.zip" />
      <NotebookView url="/design-sample.ipynb" />
      <MediaView f={sample("sample.mp3", "audio/mpeg", "")} video={false} />
    </>
  );
}
