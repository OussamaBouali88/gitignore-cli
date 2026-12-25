#!/usr/bin/env bash
# Rebuild vendor/templates.tar.gz from the latest github/gitignore main.
# Does nothing when the archive is already at that commit.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
archive="$root/vendor/templates.tar.gz"
upstream=${UPSTREAM:-https://github.com/github/gitignore}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

git clone --quiet --bare --single-branch --branch main "$upstream" "$work/upstream.git"
# --git-dir keeps this working with safe.bareRepository=explicit.
repo() {
    git --git-dir="$work/upstream.git" -c tar.umask=0002 -c core.autocrlf=false "$@"
}
latest=$(repo rev-parse main)
gzip -dc "$archive" >"$work/vendored.tar"
current=$(git get-tar-commit-id <"$work/vendored.tar")
if [[ $latest == "$current" ]]; then
    echo "Templates are up to date ($current)"
    exit 0
fi

cp "$archive" "$work/previous.tar.gz"
repo archive --format=tar.gz --prefix=gitignore-main/ -o "$work/templates.tar.gz" "$latest"
# A half-finished update would look current on the next run, so undo it on failure.
trap 'cp "$work/previous.tar.gz" "$archive"; rm -rf "$work"' EXIT
cp "$work/templates.tar.gz" "$archive"

cd "$root"
gi=$(cargo build --locked --message-format=json-render-diagnostics |
    sed -n 's/.*"executable":"\([^"]*\/gi\)".*/\1/p')
# Count with gi itself. Empty cache and config directories keep it to the new archive.
XDG_CACHE_HOME="$work/cache" XDG_CONFIG_HOME="$work/config" "$gi" list --offline >"$work/list"
count=$(wc -l <"$work/list")
echo "$((count))" >"$root/vendor/templates.count"
trap 'rm -rf "$work"' EXIT

echo "Updated templates: $current -> $latest ($((count)) templates)"
