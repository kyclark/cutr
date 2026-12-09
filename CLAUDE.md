# cutr

Rust version of `cut` that respects CSV quoting. The logic is in
`src/lib.rs`; `src/main.rs` only parses the arguments and calls `run()`.
Only `Args` and `run` are public: the crate also publishes a library,
and anything `pub` becomes API others can depend on.

## Behavior

cutr matches `cut` except where CSV quoting applies. Check changes
against `cut` on the files in `tests/inputs/`, for `-f`, `-b`, and `-c`.

- `--quotes auto` (default) uses CSV rules only when the delimiter is
  `,`. Without quoting, fields are split on the delimiter bytes and
  written unchanged.
- Input is read as bytes and need not be UTF-8.
- A line without the delimiter is printed whole; `-s` skips it.
- An open range end is stored as `usize::MAX`; `select()` limits every
  range to the input's length.
- `-s` requires `--fields`, which `run()` checks: clap's `requires` does
  not see `--fields` inside the flattened `ArgsExtract` group.
- CSV output is written by `write_csv_record`, not the csv crate's
  writer, which writes an empty record as `""` where `cut` writes an
  empty line.

## Development

- `cargo test` runs the unit tests in `src/lib.rs` and the CLI tests in
  `tests/cli.rs`, which compare output with the files in
  `tests/expected/`.
- The expected outputs come from the system `cut`, not from cutr:
  `./mk-outs.sh` regenerates them (output with quoted fields is the
  exception, written by hand in the tests). When adding a test, add its
  `cut` command to `mk-outs.sh`, run it, and confirm `git status` shows
  only the new files.
- `.gitattributes` keeps `tests/inputs` and `tests/expected` byte for
  byte; without it, git on Windows converts them to `\r\n` and the tests
  fail.
- CI (`.github/workflows/ci.yml`) runs `cargo fmt --check`, then tests,
  clippy (`-D warnings`), and `cargo install --locked` on Linux, macOS,
  and Windows. Run `cargo fmt` (80 columns, `rustfmt.toml`) and
  `cargo clippy --all-targets -- -D warnings` before committing.
- `Cargo.lock` is committed; use `--locked` so it is what gets tested.

## Releases

Read `RELEASING.md` before changing the version, tags, or
`.github/workflows/`. Pushing a `vX.Y.Z` tag runs `release.yml`, which
publishes to crates.io and then calls `github-release.yml`, which
creates the GitHub release with binaries; that one can also be run by
hand for an older tag. Do not push tags or run `cargo publish` without
the user's explicit go-ahead: crates.io never allows a version to be
re-uploaded.
