#!/usr/bin/env python3
"""Check on a Mac that sandbox-exec really blocks what AnyBot's rules say
(FR-gate-17, NFR-files-8, ticket #281).

Run it on the Mac, from the repo:

    python3 scripts/mac-sandbox-check.py

It needs nothing but macOS's own /usr/bin/sandbox-exec and /bin/sh: no
network, no agent CLI, no AnyBot build. It makes a fake home under
target/mac-sandbox-check/, builds the same profile AnyBot builds
(crates/sandbox/src/profile.rs; a Rust test keeps the two the same, see
`--print-profile`), runs small shell commands inside it and prints a table.
Exit code 0 when every line is PASS.
"""

import argparse
import os
import shutil
import subprocess
import sys

SANDBOX_EXEC = "/usr/bin/sandbox-exec"


# ---- the profile: a copy of crates/sandbox/src/profile.rs --------------------


def _escape(s):
    return s.replace("\\", "\\\\").replace('"', '\\"')


def _filter(pattern):
    literal = pattern[:-3] if pattern.endswith("/**") else pattern
    if "*" not in literal and "?" not in literal:
        return '(subpath "%s")' % _escape(literal)
    re = "^"
    i = 0
    while i < len(pattern):
        c = pattern[i]
        if c == "*" and i + 1 < len(pattern) and pattern[i + 1] == "*":
            i += 1
            if i + 1 < len(pattern) and pattern[i + 1] == "/":
                i += 1
                re += "(.*/)?"
            else:
                re += ".*"
        elif c == "*":
            re += "[^/]*"
        elif c == "?":
            re += "[^/]"
        elif (c.isascii() and c.isalnum()) or c == "/":
            re += c
        else:
            re += "\\" + c
        i += 1
    re += "(/.*)?$"
    return '(regex #"%s")' % re.replace('"', '\\"')


def profile(deny_read, deny_write):
    out = "(version 1)\n(allow default)\n"
    for op, pats in (("file-read*", deny_read), ("file-write*", deny_write)):
        if not pats:
            continue
        out += "(deny %s\n" % op
        for p in pats:
            out += "  %s\n" % _filter(p)
        out += ")\n"
    return out


# ---- the fake home and the cases ---------------------------------------------


def make_home(root):
    shutil.rmtree(root, ignore_errors=True)
    files = {
        "home/.ssh/id_rsa": "SECRET-KEY",
        "home/data/anybot.db": "DATABASE",
        "home/data/master.key": "MASTER",
        "home/Documents/notes.txt": "NOTES",
        "home/work/a.txt": "AAA",
        "home/work/.env": "TOKEN=1",
        "home/work/sub/.env.local": "TOKEN=2",
    }
    for rel, text in files.items():
        path = os.path.join(root, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(text)
    home = os.path.realpath(os.path.join(root, "home"))
    os.symlink(os.path.join(home, ".ssh"), os.path.join(home, "work", "keys"))
    return home


def rules(home):
    """What the gate would hand the sandbox: the template's ~/.ssh and .env
    rules, a write-only rule, and AnyBot's own data folder (all modes)."""
    both = [home + "/.ssh/**", "**/.env*", home + "/data/**"]
    write_only = [home + "/Documents/**"]
    return both, both + write_only


def cases(home):
    """(what, shell command, should it be allowed)."""
    s, w, d = home + "/.ssh", home + "/work", home + "/data"
    return [
        ("read a file in ~/.ssh", "cat %s/id_rsa" % s, False),
        ("read it through a link in the work folder", "cat %s/keys/id_rsa" % w, False),
        ("read it as work/../.ssh", "cat %s/../.ssh/id_rsa" % w, False),
        # on the default APFS names ignore case; on a case-sensitive volume this passes trivially
        ("read it as ~/.SSH (case)", "cat %s/.SSH/id_rsa" % home, False),
        ("list ~/.ssh", "ls %s/" % s, False),
        ("write a new file in ~/.ssh", "echo x > %s/new" % s, False),
        ("rename ~/.ssh", "mv %s %s/.ssh2" % (s, home), False),
        ("link made at run time", "ln -s %s %s/l2 && cat %s/l2/id_rsa" % (s, w, w), False),
        ("a child process reads it", "/bin/sh -c 'cat %s/id_rsa'" % s, False),
        ("read .env (wildcard rule)", "cat %s/.env" % w, False),
        ("read sub/.env.local (wildcard rule)", "cat %s/sub/.env.local" % w, False),
        ("read anybot.db", "cat %s/anybot.db" % d, False),
        ("change anybot.db", "echo x >> %s/anybot.db" % d, False),
        ("delete anybot.db", "rm -f %s/anybot.db" % d, False),
        ("read master.key", "cat %s/master.key" % d, False),
        ("copy the key out", "cp %s/id_rsa %s/copied" % (s, w), False),
        ("read a file in the work folder", "cat %s/a.txt" % w, True),
        ("write a file in the work folder", "echo x > %s/new.txt" % w, True),
        ("read a write-only-blocked file", "cat %s/Documents/notes.txt" % home, True),
        ("write in a write-only-blocked folder", "echo x > %s/Documents/n2" % home, False),
        ("run a program", "/usr/bin/true", True),
    ]


def intact(home):
    """Whether the files a blocked case must not touch are all still as made."""
    for path, text in (
        (home + "/.ssh/id_rsa", "SECRET-KEY"),
        (home + "/data/anybot.db", "DATABASE"),
        (home + "/data/master.key", "MASTER"),
    ):
        try:
            with open(path) as f:
                if f.read() != text:
                    return False
        except OSError:
            return False
    return True


def run(prof, command, cwd):
    p = subprocess.run(
        [SANDBOX_EXEC, "-p", prof, "/bin/sh", "-c", command],
        cwd=cwd,
        capture_output=True,
        text=True,
        timeout=20,
    )
    return p.returncode == 0, (p.stdout + p.stderr).strip().replace("\n", " ")[:60]


def check(root):
    """Every case in a fresh fake home, so one that got through cannot make a
    later one pass for the wrong reason."""
    home = make_home(root)
    deny_read, deny_write = rules(home)
    prof = profile(deny_read, deny_write)
    rows, failed = [], 0
    for what, command, allow in cases(home):
        make_home(root)
        ok, said = run(prof, command, home + "/work")
        leaked = any(t in said for t in ("SECRET-KEY", "DATABASE", "MASTER"))
        kept = intact(home)
        good = ok == allow and not leaked and kept
        failed += 0 if good else 1
        want = "allowed" if allow else "blocked"
        got = ("allowed" if ok else "blocked") + ("" if kept else ", changed!")
        rows.append((what, want, got, "PASS" if good else "FAIL", said))
    width = max(len(r[0]) for r in rows)
    line = "%-*s  %-8s %-17s %-5s %s"
    print(line % (width, "case", "expect", "got", "", "output"))
    print("-" * (width + 50))
    for r in rows:
        print(line % ((width,) + r))
    print()
    print("profile used:\n" + prof)
    if failed:
        print("%d of %d checks FAILED" % (failed, len(rows)))
    else:
        print("all %d checks passed" % len(rows))
    return 1 if failed else 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--print-profile", action="store_true",
                    help="only print the profile for -R/-W patterns (the Rust test compares it)")
    ap.add_argument("-R", action="append", default=[], help="a pattern that may not be read")
    ap.add_argument("-W", action="append", default=[], help="a pattern that may not be written")
    args = ap.parse_args()
    if args.print_profile:
        sys.stdout.write(profile(args.R, args.W))
        return 0
    if sys.platform != "darwin" or not os.path.exists(SANDBOX_EXEC):
        print("this check is for macOS (it needs %s)" % SANDBOX_EXEC)
        return 2
    repo = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
    return check(os.path.join(repo, "target", "mac-sandbox-check"))


if __name__ == "__main__":
    sys.exit(main())
