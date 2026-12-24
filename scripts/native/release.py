"""Stage the update feed locally. Never publish or change the configured source."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
from urllib.parse import urlsplit

KINDS = {
    "macos-pkg": ".pkg", "windows-setup": ".exe",
    "linux-desktop-deb": ".deb", "linux-deb": ".deb",
    "linux-desktop-rpm": ".rpm", "linux-rpm": ".rpm",
    "linux": "", "windows": ".exe", "macos": "",
}


def stage(specs, folder):
    result = []
    for spec in specs:
        kind, arch, filename = spec.split(":", 2)
        path = Path(filename)
        if kind not in KINDS or arch not in ("x86_64", "aarch64"):
            raise ValueError("unsupported package or architecture")
        if not path.name.endswith(KINDS[kind]) or not path.stat().st_size:
            raise ValueError("wrong package extension or empty artifact")
        # the name in the list (crates/update file_name): an installer keeps its ending
        ending = KINDS[kind] if "-" in kind else ""
        dest = folder / f"anybot-{kind}-{arch}{ending}"
        if dest.exists():
            raise ValueError("duplicate package and architecture")
        shutil.copyfile(path, dest)
        result.append(f"{kind}:{arch}:{dest}")
    return result


def main():
    args = argparse.ArgumentParser()
    args.add_argument("base")
    args.add_argument("files", nargs="+", help="kind:arch:path")
    args.add_argument("--unsigned", action="store_true",
                      help="no signature: for the installers only, AnyBot's own update refuses it")
    args.add_argument("--notes-zh")
    args.add_argument("--notes-en")
    opt = args.parse_args()
    url = urlsplit(opt.base)
    if url.scheme != "https" or not url.hostname or url.username or url.query or url.fragment:
        args.error("use a public HTTPS base URL")
    version = json.loads(Path("desktop/tauri.conf.json").read_text())["version"]
    if not all(p.isdecimal() for p in version.split(".")):
        args.error("expected a numeric release version")
    root = Path("target/native")
    root.mkdir(parents=True, exist_ok=True)
    output = root / f"feed-{version}"
    if output.exists():
        args.error("feed exists; archive the previous build first")
    key = Path.home() / ".config/anybot-dev/release.key"
    if not opt.unsigned and not key.is_file():
        args.error("missing release signing key")
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        folder = Path(tmp) / version
        folder.mkdir()
        specs = stage(opt.files, folder)
        cmd = ["cargo", "run", "--locked", "--release", "-p", "anybot-update",
               "--bin", "sign-release", "--", "--key", "none" if opt.unsigned else str(key),
               "--version", version, "--base", opt.base, "--out", tmp]
        if not opt.unsigned:
            cmd.extend(["--require-key", "release"])
        for lang, notes in [("zh", opt.notes_zh), ("en", opt.notes_en)]:
            if notes:
                cmd.extend(["--notes-" + lang, notes])
        subprocess.run(cmd + specs, check=True)
        manifest = json.loads((Path(tmp) / "latest.json").read_text())
        for entry in manifest["files"]:
            path = folder / Path(entry["url"]).name
            if hashlib.sha256(path.read_bytes()).hexdigest() != entry["sha256"]:
                raise ValueError("artifact changed during packaging")
        Path(tmp).rename(output)
    print(output)


if __name__ == "__main__":
    main()
