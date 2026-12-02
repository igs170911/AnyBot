#!/usr/bin/env bash
# Parallel work trees.
#   scripts/worktree.sh <name>            make target/wt/<name> on a new branch <name> from main
#   scripts/worktree.sh --remove <name>   remove it (refuses if unmerged or dirty)
# web/node_modules is shared with the main repo when web/package-lock.json is
# identical (a symlink), otherwise `npm ci` runs inside. The Rust target dir is
# never shared: concurrent builds delete each other's artifacts.
set -euo pipefail

common=$(git rev-parse --path-format=absolute --git-common-dir)
main=$(dirname "$common")
cd "$main"

die() { echo "worktree.sh: $*" >&2; exit 1; }
valid() { [[ $1 =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]] || die "bad name: $1"; }

remove() {
  local name=$1 dir=$main/target/wt/$1
  valid "$name"
  [ -d "$dir" ] || die "no such work tree: $dir"
  git merge-base --is-ancestor "$name" main || die "branch $name is not merged into main"
  # the shared link shows as untracked on branches made before .gitignore covered it
  [ -z "$(git -C "$dir" status --porcelain | grep -v '^?? web/node_modules$' || true)" ] ||
    die "work tree $dir has uncommitted changes"
  # the link goes first so that git never follows it into the main repo
  [ -L "$dir/web/node_modules" ] && rm "$dir/web/node_modules"
  git worktree remove "$dir"
  git branch -d "$name" >/dev/null
  echo "removed $dir"
}

make_one() {
  local name=$1 dir=$main/target/wt/$1
  valid "$name"
  [ ! -e "$dir" ] || die "already exists: $dir"
  git worktree add --quiet "$dir" -b "$name" main
  local shared=$main/web/node_modules
  if cmp -s "$main/web/package-lock.json" "$dir/web/package-lock.json" && [ -f "$shared/.package-lock.json" ]; then
    ln -s "$shared" "$dir/web/node_modules"
    # the web-check target runs `npm ci` when node_modules/.package-lock.json is not
    # newer than package-lock.json; that must never run through the link
    touch -d "@$(($(stat -c %Y "$shared/.package-lock.json") - 1))" "$dir/web/package-lock.json"
  else
    (cd "$dir/web" && npm ci --silent)
  fi
  echo "$dir"
}

case "${1:-}" in
  --remove) [ $# -eq 2 ] || die "usage: $0 --remove <name>"; remove "$2" ;;
  ""|-*) die "usage: $0 <name> | --remove <name>" ;;
  *) [ $# -eq 1 ] || die "usage: $0 <name>"; make_one "$1" ;;
esac
