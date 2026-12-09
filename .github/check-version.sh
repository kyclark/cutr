#!/usr/bin/env bash
# Usage: check-version.sh VERSION
# Fails unless VERSION (a release tag without its "v") matches the
# package version in Cargo.toml and has a "## [VERSION]" heading in
# CHANGELOG.md. Run from the repository root.
set -euo pipefail

version=${1:?usage: check-version.sh VERSION}
cargo_version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
status=0

if [[ "$version" != "$cargo_version" ]]; then
    echo "::error::Tag v$version does not match Cargo.toml version $cargo_version"
    status=1
fi

if ! grep -q "^## \[$version\]" CHANGELOG.md; then
    echo "::error::CHANGELOG.md has no \"## [$version]\" entry"
    status=1
fi

[[ $status -eq 0 ]] && echo "Version $version is consistent"
exit $status
