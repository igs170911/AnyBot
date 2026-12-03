#!/usr/bin/env python3
"""Inspect, merge, and slice PDF files cleanly."""
import json
import sys
from pathlib import Path


def parse_pages(spec: str, total: int) -> list[int]:
    out: list[int] = []
    for part in spec.split(","):
        part = part.strip()
        if not part:
            continue
        if "-" in part:
            a, b = part.split("-", 1)
            start, end = max(1, int(a)), min(total, int(b))
            out.extend(range(start - 1, end))
        else:
            idx = int(part) - 1
            if 0 <= idx < total:
                out.append(idx)
    return out


def cmd_inspect(path: str) -> int:
    from pypdf import PdfReader

    r = PdfReader(path)
    fields = r.get_fields() or {}
    sample_chars = sum(len((r.pages[i].extract_text() or "").strip()) for i in range(min(3, len(r.pages))))
    first_box = r.pages[0].mediabox if r.pages else None
    info = {
        "file": path,
        "pages": len(r.pages),
        "encrypted": r.is_encrypted,
        "page_size_pt": [float(first_box.width), float(first_box.height)] if first_box else None,
        "first_pages_text_chars": sample_chars,
        "likely_scanned": len(r.pages) > 0 and sample_chars < 20,
        "form_fields": [
            {"name": k, "type": str(v.get("/FT", "")), "value": str(v.get("/V", ""))}
            for k, v in list(fields.items())[:50]
        ],
    }
    print(json.dumps(info, ensure_ascii=False, indent=2))
    return 0


def cmd_merge(out_path: str, inputs: list[str]) -> int:
    from pypdf import PdfWriter

    w = PdfWriter()
    for p in inputs:
        w.append(p)
    with open(out_path, "wb") as f:
        w.write(f)
    print(f"Merged {len(inputs)} files -> {out_path} ({len(w.pages)} pages)")
    return 0


def cmd_slice(in_path: str, out_path: str, spec: str) -> int:
    from pypdf import PdfReader, PdfWriter

    r = PdfReader(in_path)
    idxs = parse_pages(spec, len(r.pages))
    if not idxs:
        print(f"No valid pages in '{spec}' (document has {len(r.pages)} pages)", file=sys.stderr)
        return 1
    w = PdfWriter()
    for i in idxs:
        w.add_page(r.pages[i])
    with open(out_path, "wb") as f:
        w.write(f)
    print(f"Wrote {len(idxs)} pages -> {out_path}")
    return 0


def main() -> int:
    if len(sys.argv) < 3:
        print("Usage: pdf_tool.py inspect <in.pdf> | merge <out.pdf> <in1.pdf> ... | slice <in.pdf> <out.pdf> <pages>", file=sys.stderr)
        return 2
    op = sys.argv[1]
    if op == "inspect":
        return cmd_inspect(sys.argv[2])
    if op == "merge" and len(sys.argv) >= 4:
        return cmd_merge(sys.argv[2], sys.argv[3:])
    if op == "slice" and len(sys.argv) >= 5:
        return cmd_slice(sys.argv[2], sys.argv[3], sys.argv[4])
    print(f"Invalid arguments for '{op}'", file=sys.stderr)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
