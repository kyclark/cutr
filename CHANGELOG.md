# Changelog

## [Unreleased]

### Added

- `--quotes auto|on|off` controls whether `--fields` follows CSV quoting
  rules. `auto`, the default, is `on` for a comma delimiter and `off` for
  any other.
- With quoting on, an unclosed quote is now an error ("unclosed quote
  starting on line N") instead of silently swallowing the rest of the
  file.

### Changed

- Tab-delimited input (the default) no longer follows CSV quoting rules.
  A field starting with `"` used to swallow every following line until
  the next quote, and fields containing `"` were rewritten (`12" vinyl`
  became `"12"" vinyl"`). Fields are now printed exactly as read, like
  `cut`. Use `--quotes on` for the old behavior.

### Fixed

- Rows with different numbers of fields no longer stop `--fields` with
  "found record with N fields, but the previous record has M fields".
- With quoting off, a missing field prints an empty line, as `cut` does,
  instead of `""`.

## [0.1.0] - 2024

- First release.
