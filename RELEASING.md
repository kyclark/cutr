# Releasing cutr

cutr is published on crates.io (`cargo install cutr`), with prebuilt
binaries on each GitHub release for people without Rust. Pushing a
`vX.Y.Z` tag runs `.github/workflows/release.yml`, which:

1. checks that the tag matches the version in `Cargo.toml` and that
   `CHANGELOG.md` has an entry for it (`.github/check-version.sh`),
2. runs CI (`ci.yml`: formatting, tests, clippy, and `cargo install
   --locked` on Linux and Windows; macOS is left out here because its
   runners are often scarce, but CI tests it on every push and pull
   request, so check that `main` passed on macOS before tagging),
3. publishes to crates.io,
4. creates the GitHub release, with notes copied from `CHANGELOG.md`,
   and attaches binaries for Linux (x86_64), macOS (Intel and Apple
   Silicon), and Windows (x86_64).

Each step runs only if the ones before it succeed, so a failed check
or test publishes nothing. Commits to `main` publish nothing.

## One-time setup: crates.io trusted publishing

The workflow has no stored crates.io token. It uses trusted publishing:
crates.io accepts a short-lived token from GitHub for this repository
and workflow only. On crates.io, open cutr → Settings → Trusted
Publishing, and add a GitHub publisher with:

- Repository owner: `kyclark`
- Repository name: `cutr`
- Workflow filename: `release.yml`
- Environment: `release`

Renaming the workflow file or the environment breaks publishing until
this entry is updated.

## Release steps

1. Make sure CI passed on `main`.
2. Bump `version` in `Cargo.toml` (e.g., `0.3.1`), then run `cargo build`
   so `Cargo.lock` picks up the new version. `Cargo.lock` is committed
   and published, so `cargo install cutr` uses exactly the tested
   dependency versions.
3. Add a `## [0.3.1] - YYYY-MM-DD` section to the top of `CHANGELOG.md`.
4. Check, commit, tag, and push:
   ```
   .github/check-version.sh 0.3.1
   git commit -am "Bump version to 0.3.1"
   git tag -a v0.3.1 -m "Release cutr version 0.3.1"
   git push origin main v0.3.1
   ```
   Or make the version bump in a pull request, merge it, and then tag
   `main`.
5. Watch the run at https://github.com/kyclark/cutr/actions (or
   `gh run list`). When it succeeds, https://crates.io/crates/cutr shows
   the new version, and the GitHub release has four binaries attached.
6. Check what users get: `cargo install cutr` and `cutr --version`.

## A tag without a GitHub release

`github-release.yml` creates the GitHub release and attaches the
binaries; `release.yml` runs it for each new tag. For a tag that has no
GitHub release (v0.1.0 to v0.3.0 were pushed before these workflows),
run it by hand. It builds from the tag and takes the notes from that
tag's `CHANGELOG.md`:

```
gh workflow run github-release.yml -f tag=v0.3.0
```

It fails if the release already exists; delete that release first to
remake it.

## If something goes wrong

- **A version can never be re-uploaded to crates.io**, even if yanked.
  Fix the problem and release the next version. A broken version can
  be yanked (`cargo yank --version X.Y.Z`, or on crates.io under the
  crate's versions) so new installs skip it. `cargo yank` needs an API
  token with the yank scope; a publish-only token is refused.
- **The check fails** (tag does not match): delete the tag, fix
  `Cargo.toml` or `CHANGELOG.md`, and tag again. Nothing was published.
  ```
  git tag -d v0.3.1 && git push origin :refs/tags/v0.3.1
  ```
- **macOS jobs cancelled with "not acquired by Runner ... capacity
  constraints"**: GitHub had no macOS runner free. Re-run only the
  failed jobs; the rest continues once they pass:
  ```
  gh run rerun <run-id> --failed
  ```
- **Publishing fails with an authentication error**: check the trusted
  publisher entry above.
- **Publishing succeeded but the GitHub release or a binary failed**:
  re-run the failed jobs.
- **Publishing by hand**: `cargo publish` still works from a clean
  checkout of the tag, with your own crates.io token.

## History

0.1.0 could not be installed on Rust 1.80 and later (a dependency pinned
an old `time` crate) and is yanked. The monthly scheduled CI run exists
to catch that kind of breakage early.
