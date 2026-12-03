// Pre-compresses the built page for the server to embed (M2.5-26).
// Each text asset of 1 KiB or more becomes `name.br` and `name.gz`, and the
// original is removed: the server sends the encoding the browser accepts and
// unpacks the gzip copy for the rare client that accepts neither. The page,
// the worker and the manifest stay as they are (small, and checked by name).
//   node scripts/compress.mjs [dist]
import {
  readdirSync,
  readFileSync,
  statSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import { brotliCompressSync, constants, gzipSync } from "node:zlib";

const dist = path.resolve(
  process.argv[2] ?? path.join(import.meta.dirname, "../dist"),
);
const TEXT = /\.(js|mjs|css|html|svg|json|txt)$/;
const KEEP = new Set(["index.html", "sw.js", "manifest.webmanifest"]);
const MIN = 1024;

function* walk(dir) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) yield* walk(p);
    else yield p;
  }
}

let before = 0;
let after = 0;
for (const file of walk(dist)) {
  const rel = path.relative(dist, file).split(path.sep).join("/");
  if (!TEXT.test(rel) || KEEP.has(rel) || statSync(file).size < MIN) continue;
  const raw = readFileSync(file);
  const gz = gzipSync(raw, { level: 9 });
  if (gz.length > raw.length * 0.9) continue;
  const br = brotliCompressSync(raw, {
    params: {
      [constants.BROTLI_PARAM_QUALITY]: 11,
      [constants.BROTLI_PARAM_SIZE_HINT]: raw.length,
    },
  });
  writeFileSync(`${file}.gz`, gz);
  writeFileSync(`${file}.br`, br);
  unlinkSync(file);
  before += raw.length;
  after += gz.length + br.length;
}
console.log(
  `compressed ${(before / 1e6).toFixed(2)} MB of text into ${(after / 1e6).toFixed(2)} MB (br + gz)`,
);
