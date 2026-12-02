"""Refresh the `ids` list in scripts/fr-scope.json from the Leantime spec pages.

Every FR-/NFR- id on the spec pages in `pages` is written to `ids` (sorted).
`later` (deliberately after M2.5, with the reason) and `untested` (in scope but
no test yet, with the reason) are kept as they are; ids that no longer appear on
any page are reported so they can be removed by hand.

  python3 -I scripts/fr-scope.py              fetch the pages with scripts/leantime.py
  python3 -I scripts/fr-scope.py <dir>        read saved pages <dir>/w<articleId>.json instead

Run from the repo root. scripts/check-fr.mjs uses the result (make check).
"""
import html, json, pathlib, re, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SCOPE = ROOT / "scripts" / "fr-scope.json"
ID = re.compile(r"\b(N?FR-[a-z]+-\d+)\b")


def page_text(article, saved):
    path = pathlib.Path(saved) / f"w{article}.json" if saved else ROOT / "target" / "fr-pages" / f"w{article}.json"
    if not saved:
        path.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run([sys.executable, "-I", str(ROOT / "scripts" / "leantime.py"), "wiki-get", str(article), str(path)],
                       check=True, cwd=ROOT)
    body = json.loads(path.read_text()).get("description") or ""
    return html.unescape(re.sub(r"<[^>]+>", " ", body))


def key(i):
    kind, area, n = i.split("-")
    return (area, kind, int(n))


def main(argv):
    scope = json.loads(SCOPE.read_text())
    ids = set()
    for article in scope["pages"].values():
        ids.update(ID.findall(page_text(article, argv[0] if argv else None)))
    scope["ids"] = sorted(ids, key=key)
    for section in ("later", "untested"):
        for i in scope[section]:
            if i not in ids:
                print(f"{section}: {i} is no longer on any spec page; remove it")
    SCOPE.write_text(json.dumps(scope, ensure_ascii=False, indent=2) + "\n")
    print(f"{len(ids)} ids from {len(scope['pages'])} pages")


if __name__ == "__main__":
    main(sys.argv[1:])
