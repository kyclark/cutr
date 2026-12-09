# Changelog

## [0.3.0] - 2026-12-09

### Added

- Open-ended ranges, as in `cut`: `N-` selects N through the end of the
  line and `-M` selects 1 through M, for `--fields`, `--bytes`, and
  `--chars` (e.g., `-f 2-`, `-c -3`, `-f -2,4-`).
- `-s`/`--only-delimited` skips lines that do not contain the delimiter.

### Changed

- A line without the delimiter is now printed whole, whatever fields are
  selected, as `cut` does. Previously it was treated as a single field, so
  `-f 2` printed an empty line for it. Use `-s` to skip such lines.
- The program is now in `src/lib.rs`, with a thin `src/main.rs`.

### Fixed

- With CSV quoting, a row without any of the selected fields printed `""`
  instead of an empty line.

## [0.2.0] - 2026-12-09

### Fixed

- `cargo install cutr` failed on Rust 1.80 and later: 0.1.0 depended on
  `cargo-release`, and its published `Cargo.lock` pinned `time` 0.3.34,
  which no longer compiles. That dependency is gone, and `Cargo.lock` is
  now committed so the published one is tested.
- With a tab delimiter (the default), a field starting with `"` swallowed
  every following line until the next quote, without an error. See
  `--quotes` below.
- Rows with different numbers of fields no longer stop `--fields` with
  "found record with N fields, but the previous record has M fields".
- Blank lines are kept in `--fields` output instead of being dropped.
- Input that is not valid UTF-8 no longer fails: `--fields` and
  `--bytes` work on the raw bytes, and `--chars` shows invalid bytes as
  U+FFFD.
- A file that can't be read (e.g., a directory) no longer stops the
  remaining files from being processed.
- Piping output into a command that exits early (e.g., `head`) no longer
  panics or prints "Broken pipe".
- With quoting off, a missing field prints an empty line, as `cut` does,
  instead of `""`.

### Added

- `--quotes auto|on|off` controls whether `--fields` follows CSV quoting
  rules. `auto`, the default, is `on` for a comma delimiter and `off` for
  any other.
- With quoting on, an unclosed quote is an error ("unclosed quote
  starting on line N") instead of silently swallowing the rest of the
  file.

### Changed

- Tab-delimited input no longer follows CSV quoting rules by default:
  fields are printed exactly as read, like `cut`. Previously, fields
  containing `"` were rewritten (`12" vinyl` became `"12"" vinyl"`). Use
  `--quotes on` for the old behavior.
- Exit with status 1 if any input file can't be opened or read (the other
  files are still processed). Previously a missing file still exited 0.
- Delimiter errors name the option (`--delimiter` or
  `--output-delimiter`) instead of `--delim`.
- Lines may end in `\r\n` in every mode.
- Output is buffered, which is faster for large inputs.
- License changed from MIT to BSD-3-Clause.
- Valid crates.io categories and keywords.

## [0.1.0] - 2024-03-04

- First release.
