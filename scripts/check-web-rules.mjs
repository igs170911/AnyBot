// Deterministic web architecture rules:
// 1. web/package.json pins exact versions (no ^ or ~ ranges).
// 2. Clipboard writes go through web/src/lib/clipboard.ts (copyText), never navigator.clipboard.
// 3. Top-level feature folders (web/src/features/<A>) do not import another feature folder (<B>).
// 4. Feature components do not call fetch() directly; requests go through web/src/lib/.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";

function walk(dir) {
  if (!existsSync(dir)) return [];
  const out = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) out.push(...walk(full));
    else out.push(full);
  }
  return out;
}

function isSource(file) {
  return /\.(ts|tsx)$/.test(file) && !/(\.test|\.testutil)\.(ts|tsx)$/.test(file);
}

/** Strip line and block comments so comment text never causes false positives. */
function stripComments(code) {
  return code
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/(^|[^:\\])\/\/.*$/gm, "$1");
}

function checkPackageJson(root, errors) {
  const pkgPath = path.join(root, "web/package.json");
  if (!existsSync(pkgPath)) return;
  const pkg = JSON.parse(readFileSync(pkgPath, "utf8"));
  for (const sec of ["dependencies", "devDependencies"]) {
    for (const [name, ver] of Object.entries(pkg[sec] ?? {})) {
      if (typeof ver === "string" && /^[~^*<>]/.test(ver.trim())) {
        errors.push(
          `web/package.json: ${sec}.${name}="${ver}" must be an exact version (remove ^ or ~).`,
        );
      }
    }
  }
}

export function checkWebRules(root) {
  const errors = [];
  checkPackageJson(root, errors);

  const srcRoot = path.join(root, "web/src");
  const featRoot = path.join(srcRoot, "features");
  const clipboardFile = path.normalize(path.join(srcRoot, "lib/clipboard.ts"));

  for (const file of walk(srcRoot).filter(isSource)) {
    const rel = path.relative(root, file).replaceAll(path.sep, "/");
    const code = stripComments(readFileSync(file, "utf8"));

    if (path.normalize(file) !== clipboardFile && /\bnavigator\.clipboard\b/.test(code)) {
      errors.push(
        `${rel}: use copyText() from web/src/lib/clipboard.ts instead of navigator.clipboard (LAN http:// blocks navigator.clipboard).`,
      );
    }

    if (!file.startsWith(featRoot + path.sep)) continue;

    if (/(?<![.\w$])fetch\s*\(/.test(code)) {
      errors.push(
        `${rel}: call the server through web/src/lib/ instead of calling fetch() directly in features/.`,
      );
    }

    const fromTop = path.relative(featRoot, file).split(path.sep)[0];
    const importRe = /(?:from|import)\s+["'](\.[^"']+)["']/g;
    for (const m of code.matchAll(importRe)) {
      const target = path.normalize(path.join(path.dirname(file), m[1]));
      if (!target.startsWith(featRoot + path.sep)) continue;
      const toTop = path.relative(featRoot, target).split(path.sep)[0];
      if (toTop && toTop !== fromTop) {
        errors.push(
          `${rel}: cross-feature import "${m[1]}" (${fromTop} -> ${toTop}) is not allowed; move shared code to web/src/ui/ or web/src/lib/.`,
        );
      }
    }
  }

  return errors;
}

if (process.argv[1] === import.meta.filename) {
  const root = path.resolve(import.meta.dirname, "..");
  const errors = checkWebRules(root);
  for (const e of errors) console.error(e);
  process.exit(errors.length ? 1 : 0);
}
