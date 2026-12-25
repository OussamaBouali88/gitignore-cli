#!/usr/bin/env bash
# Check that vendor/templates.tar.gz holds exactly what github/gitignore published.
# The reference is upstream itself, so editing this repository cannot fake a match.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
upstream=${UPSTREAM:-https://github.com/github/gitignore}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fail() {
    echo "verify-templates: $*" >&2
    exit 1
}

gzip -dc "$root/vendor/templates.tar.gz" >"$work/vendored.tar"
commit=$(git get-tar-commit-id <"$work/vendored.tar") || fail "the archive names no commit"

git clone --quiet --bare --single-branch --branch main "$upstream" "$work/upstream.git"
# --git-dir keeps this working with safe.bareRepository=explicit.
repo() {
    git --git-dir="$work/upstream.git" -c tar.umask=0002 -c core.autocrlf=false "$@"
}
# GitHub can serve commits from forks by ID, so require a place in main's history.
repo merge-base --is-ancestor "$commit" main 2>/dev/null ||
    fail "commit $commit is not on upstream main"

# Compare uncompressed: gzip output can differ between tool versions.
repo archive --format=tar --prefix=gitignore-main/ -o "$work/upstream.tar" "$commit"
cmp -s "$work/vendored.tar" "$work/upstream.tar" ||
    fail "the archive differs from upstream commit $commit"

echo "Templates match github/gitignore at $commit"
