use anyhow::{anyhow, bail, Result};
use clap::{Parser, ValueEnum};
use csv::ReaderBuilder;
use regex::Regex;
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Write},
    num::NonZeroUsize,
    ops::Range,
    process::ExitCode,
};

#[derive(Debug, Parser)]
#[command(author, version, about)]
/// Rust version of `cut`
pub struct Args {
    /// Input file(s)
    #[arg(default_value = "-")]
    files: Vec<String>,

    /// Field delimiter
    #[arg(short, long, value_name = "DELIMITER", default_value = "\t")]
    delimiter: String,

    /// Output field delimiter [default: the input delimiter]
    #[arg(short, long, value_name = "OUTPUT_DELIMITER")]
    output_delimiter: Option<String>,

    /// Quoting for --fields: auto, on, off
    ///
    /// "on" follows CSV quoting rules, so a quoted field may contain the
    /// delimiter or a line break. "off" treats quotes as ordinary
    /// characters, like cut. "auto" is "on" for a comma delimiter and
    /// "off" for any other.
    #[arg(
        long,
        value_enum,
        value_name = "MODE",
        default_value_t = Quotes::Auto,
        hide_possible_values = true
    )]
    quotes: Quotes,

    /// Skip lines without the delimiter (with --fields)
    ///
    /// Without this, a line with no delimiter is printed whole, whatever
    /// fields are selected, as cut does.
    #[arg(short = 's', long)]
    only_delimited: bool,

    #[command(flatten)]
    extract: ArgsExtract,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Quotes {
    Auto,
    On,
    Off,
}

// allow_hyphen_values lets a list start with "-", as in "-f -3".
#[derive(Debug, clap::Args)]
#[group(required = true, multiple = false)]
struct ArgsExtract {
    /// Selected fields
    #[arg(short, long, value_name = "FIELDS", allow_hyphen_values = true)]
    fields: Option<String>,

    /// Selected bytes
    #[arg(short, long, value_name = "BYTES", allow_hyphen_values = true)]
    bytes: Option<String>,

    /// Selected chars
    #[arg(short, long, value_name = "CHARS", allow_hyphen_values = true)]
    chars: Option<String>,
}

type PositionList = Vec<Range<usize>>;

#[derive(Debug)]
enum Extract {
    Fields(PositionList),
    Bytes(PositionList),
    Chars(PositionList),
}

/// Settings shared by every input file
#[derive(Debug)]
struct Config {
    extract: Extract,
    delimiter: u8,
    output_delimiter: u8,
    quoting: bool,
    only_delimited: bool,
}

// --------------------------------------------------
/// Processes every file, reporting each file's errors and continuing with
/// the next. Returns failure if any file could not be read. Errors that
/// apply to every file (e.g., a bad --fields list) are returned as `Err`
/// before any file is read.
pub fn run(args: Args) -> Result<ExitCode> {
    let delimiter = parse_delimiter("--delimiter", &args.delimiter)?;
    let output_delimiter = args
        .output_delimiter
        .map(|val| parse_delimiter("--output-delimiter", &val))
        .transpose()?
        .unwrap_or(delimiter);

    let quoting = match args.quotes {
        Quotes::On => true,
        Quotes::Off => false,
        Quotes::Auto => delimiter == b',',
    };

    let extract = if let Some(fields) =
        args.extract.fields.map(parse_pos).transpose()?
    {
        Extract::Fields(fields)
    } else if let Some(bytes) =
        args.extract.bytes.map(parse_pos).transpose()?
    {
        Extract::Bytes(bytes)
    } else if let Some(chars) =
        args.extract.chars.map(parse_pos).transpose()?
    {
        Extract::Chars(chars)
    } else {
        unreachable!("Must have --fields, --bytes, or --chars");
    };

    // Checked here rather than with clap's `requires`, which does not see
    // --fields inside the flattened ArgsExtract group.
    if args.only_delimited && !matches!(extract, Extract::Fields(_)) {
        bail!("--only-delimited can only be used with --fields");
    }

    let config = Config {
        extract,
        delimiter,
        output_delimiter,
        quoting,
        only_delimited: args.only_delimited,
    };

    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut had_error = false;

    for filename in &args.files {
        let result = open(filename)
            .and_then(|file| cut(file, &config, &mut out))
            // Flush before reporting an error so that stdout and stderr
            // appear in order.
            .and_then(|_| out.flush().map_err(From::from));

        if let Err(e) = result {
            // The reader went away (e.g., piped into `head`): stop quietly.
            if is_broken_pipe(&e) {
                return Ok(ExitCode::SUCCESS);
            }
            let _ = out.flush();
            eprintln!("{filename}: {e}");
            had_error = true;
        }
    }

    Ok(if had_error {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

// --------------------------------------------------
/// Writes the selected parts of one input to `out`.
fn cut(
    file: Box<dyn BufRead>,
    config: &Config,
    out: &mut impl Write,
) -> Result<()> {
    match &config.extract {
        Extract::Fields(field_pos) if config.quoting => {
            cut_csv(file, config, field_pos, out)?
        }
        Extract::Fields(field_pos) => {
            // Without quoting, split each line on the delimiter and write
            // the fields exactly as read, like cut. This keeps blank lines
            // and does not require valid UTF-8.
            for line in lines(file) {
                let line = line?;
                let fields: Vec<_> =
                    line.split(|&b| b == config.delimiter).collect();

                // A line without the delimiter (including a blank line) is
                // printed whole or, with -s, skipped.
                if fields.len() == 1 {
                    if !config.only_delimited {
                        out.write_all(&line)?;
                        out.write_all(b"\n")?;
                    }
                    continue;
                }

                for (i, field) in
                    extract_fields(&fields, field_pos).iter().enumerate()
                {
                    if i > 0 {
                        out.write_all(&[config.output_delimiter])?;
                    }
                    out.write_all(field)?;
                }
                out.write_all(b"\n")?;
            }
        }
        Extract::Bytes(byte_pos) => {
            for line in lines(file) {
                writeln!(out, "{}", extract_bytes(&line?, byte_pos))?;
            }
        }
        Extract::Chars(char_pos) => {
            for line in lines(file) {
                // Invalid UTF-8 becomes U+FFFD rather than an error.
                let line = line?;
                let text = String::from_utf8_lossy(&line);
                writeln!(out, "{}", extract_chars(&text, char_pos))?;
            }
        }
    }

    Ok(())
}

// --------------------------------------------------
/// --fields with CSV quoting rules: fields may be quoted, and output
/// fields are quoted where needed.
fn cut_csv(
    file: Box<dyn BufRead>,
    config: &Config,
    field_pos: &[Range<usize>],
    out: &mut impl Write,
) -> Result<()> {
    let mut reader = ReaderBuilder::new()
        .delimiter(config.delimiter)
        .has_headers(false)
        // Allow rows with different numbers of fields, as cut does.
        .flexible(true)
        .from_reader(QuoteCheck::new(file, config.delimiter));

    // Byte records, so that input need not be valid UTF-8
    for record in reader.byte_records() {
        let record = record?;
        let fields: Vec<_> = record.iter().collect();

        // A record with no delimiter outside quotes is printed whole or,
        // with -s, skipped.
        if fields.len() == 1 {
            if !config.only_delimited {
                write_csv_record(out, &fields, config.output_delimiter)?;
            }
            continue;
        }

        let selected = extract_fields(&fields, field_pos);
        write_csv_record(out, &selected, config.output_delimiter)?;
    }

    // The csv crate silently treats everything after an unclosed quote as
    // one field, so report it.
    if let Some(line) = reader.get_ref().unclosed_quote() {
        bail!("unclosed quote starting on line {line}");
    }

    Ok(())
}

// --------------------------------------------------
/// The lines of the input as bytes, without the "\n" or "\r\n" ending
fn lines(file: Box<dyn BufRead>) -> impl Iterator<Item = io::Result<Vec<u8>>> {
    file.split(b'\n').map(|line| {
        line.map(|mut line| {
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            line
        })
    })
}

// --------------------------------------------------
/// Whether an error, possibly wrapped by the csv crate, is a broken pipe.
fn is_broken_pipe(err: &anyhow::Error) -> bool {
    let io_err = err.downcast_ref::<io::Error>().or_else(|| {
        err.downcast_ref::<csv::Error>().and_then(|e| match e.kind() {
            csv::ErrorKind::Io(io_err) => Some(io_err),
            _ => None,
        })
    });
    io_err.is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
}

// --------------------------------------------------
/// Passes input through unchanged while tracking CSV quoting, so that an
/// unclosed quote can be reported once the input is exhausted. Follows the
/// csv crate's rules: a quote opens a quoted field only at the start of a
/// field, "" inside a quoted field is a literal quote, and \r, \n, or
/// \r\n end a record.
struct QuoteCheck<R> {
    inner: R,
    delimiter: u8,
    state: QuoteState,
    line: usize,
    open_line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuoteState {
    FieldStart,
    Unquoted,
    Quoted,
    QuoteInQuoted,
}

impl<R> QuoteCheck<R> {
    fn new(inner: R, delimiter: u8) -> Self {
        QuoteCheck {
            inner,
            delimiter,
            state: QuoteState::FieldStart,
            line: 1,
            open_line: 0,
        }
    }

    /// The line where an unclosed quote started, if the input read so far
    /// ends inside a quoted field.
    fn unclosed_quote(&self) -> Option<usize> {
        (self.state == QuoteState::Quoted).then_some(self.open_line)
    }

    fn scan(&mut self, bytes: &[u8]) {
        use QuoteState::*;
        for &byte in bytes {
            let ends_field =
                byte == self.delimiter || byte == b'\n' || byte == b'\r';
            self.state = match (self.state, byte) {
                (FieldStart, b'"') => {
                    self.open_line = self.line;
                    Quoted
                }
                (Quoted, b'"') => QuoteInQuoted,
                (Quoted, _) => Quoted,
                (QuoteInQuoted, b'"') => Quoted,
                (_, _) if ends_field => FieldStart,
                (_, _) => Unquoted,
            };
            if byte == b'\n' {
                self.line += 1;
            }
        }
    }
}

impl<R: Read> Read for QuoteCheck<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let num_read = self.inner.read(buf)?;
        self.scan(&buf[..num_read]);
        Ok(num_read)
    }
}

// --------------------------------------------------
fn parse_delimiter(option: &str, delimiter: &str) -> Result<u8> {
    match delimiter.as_bytes() {
        [byte] => Ok(*byte),
        _ => bail!(r#"{option} "{delimiter}" must be a single byte"#),
    }
}

// --------------------------------------------------
fn open(filename: &str) -> Result<Box<dyn BufRead>> {
    match filename {
        "-" => Ok(Box::new(BufReader::new(io::stdin()))),
        _ => Ok(Box::new(BufReader::new(File::open(filename)?))),
    }
}

// --------------------------------------------------
// Parse an index from a string representation of an integer.
// Ensures the number is non-zero.
// Ensures the number does not start with '+'.
// Returns an index, which is a non-negative integer that is
// one less than the number represented by the original input.
fn parse_index(input: &str) -> Result<usize> {
    let value_error = || anyhow!(r#"illegal list value: "{input}""#);
    if input.starts_with('+') {
        return Err(value_error());
    }
    input
        .parse::<NonZeroUsize>()
        .map(|n| usize::from(n) - 1)
        .map_err(|_| value_error())
}

// --------------------------------------------------
// Parse a list of positions such as "1,3-5,7-". Like cut, "N-" means N
// through the end and "-M" means 1 through M. An open end is stored as
// usize::MAX, so users of the ranges must limit them to the input's
// length (see `select`).
fn parse_pos(range: String) -> Result<PositionList> {
    let range_re = Regex::new(r"^(\d*)-(\d*)$").unwrap();
    range
        .split(',')
        .map(|val| {
            parse_index(val).map(|n| n..n + 1).or_else(|e| {
                range_re.captures(val).ok_or(e).and_then(|captures| {
                    match (&captures[1], &captures[2]) {
                        ("", "") => Err(anyhow!(r#"illegal list value: "{val}""#)),
                        (start, "") => Ok(parse_index(start)?..usize::MAX),
                        ("", end) => Ok(0..parse_index(end)? + 1),
                        (start, end) => {
                            let n1 = parse_index(start)?;
                            let n2 = parse_index(end)?;
                            if n1 >= n2 {
                                bail!(
                                    "First number in range ({}) \
                                    must be lower than second number ({})",
                                    n1 + 1,
                                    n2 + 1
                                );
                            }
                            Ok(n1..n2 + 1)
                        }
                    }
                })
            })
        })
        .collect()
}

// --------------------------------------------------
/// Writes one CSV record, quoting a field only when it contains the
/// delimiter, a quote, or a line break, and doubling any quotes inside.
/// Unlike the csv crate's writer, an empty record is an empty line, as
/// in cut.
fn write_csv_record(
    out: &mut impl Write,
    fields: &[&[u8]],
    delimiter: u8,
) -> io::Result<()> {
    for (i, field) in fields.iter().enumerate() {
        if i > 0 {
            out.write_all(&[delimiter])?;
        }
        let needs_quotes = field
            .iter()
            .any(|&b| b == delimiter || matches!(b, b'"' | b'\n' | b'\r'));
        if needs_quotes {
            out.write_all(b"\"")?;
            for part in field.split_inclusive(|&b| b == b'"') {
                out.write_all(part)?;
                if part.last() == Some(&b'"') {
                    out.write_all(b"\"")?;
                }
            }
            out.write_all(b"\"")?;
        } else {
            out.write_all(field)?;
        }
    }
    out.write_all(b"\n")
}

// --------------------------------------------------
/// The items at the given positions, in the order given. Positions past
/// the end are skipped, which also limits open-ended ranges.
fn select<'a, T>(
    items: &'a [T],
    positions: &'a [Range<usize>],
) -> impl Iterator<Item = &'a T> {
    let len = items.len();
    positions
        .iter()
        .flat_map(move |range| &items[range.start.min(len)..range.end.min(len)])
}

// --------------------------------------------------
fn extract_fields<'a>(
    fields: &[&'a [u8]],
    field_pos: &[Range<usize>],
) -> Vec<&'a [u8]> {
    select(fields, field_pos).copied().collect()
}

// --------------------------------------------------
fn extract_bytes(bytes: &[u8], byte_pos: &[Range<usize>]) -> String {
    let selected: Vec<u8> = select(bytes, byte_pos).copied().collect();
    String::from_utf8_lossy(&selected).into_owned()
}

// --------------------------------------------------
fn extract_chars(line: &str, char_pos: &[Range<usize>]) -> String {
    let chars: Vec<char> = line.chars().collect();
    select(&chars, char_pos).collect()
}

// --------------------------------------------------
#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod unit_tests {
    use super::{
        extract_bytes, extract_chars, extract_fields, parse_delimiter,
        parse_pos, select, write_csv_record, QuoteCheck,
    };
        use pretty_assertions::assert_eq;
    use std::io::Read;

    fn unclosed_quote(input: &str) -> Option<usize> {
        let mut check = QuoteCheck::new(input.as_bytes(), b',');
        let mut out = String::new();
        check.read_to_string(&mut out).unwrap();
        assert_eq!(out, input, "input must pass through unchanged");
        check.unclosed_quote()
    }

    #[test]
    fn test_quote_check() {
        // Well-formed input
        assert_eq!(unclosed_quote(""), None);
        assert_eq!(unclosed_quote("a,b\nc,d\n"), None);
        assert_eq!(unclosed_quote("\"a,b\",c\n"), None);
        assert_eq!(unclosed_quote("\"a\nb\",c\n"), None);
        assert_eq!(unclosed_quote("\"say \"\"hi\"\"\",x\n"), None);
        assert_eq!(unclosed_quote("\"\",x\n"), None);
        assert_eq!(unclosed_quote("\"a\""), None);

        // A quote after the start of a field is an ordinary character
        assert_eq!(unclosed_quote("12\" vinyl,$20\n"), None);
        assert_eq!(unclosed_quote("a,b\"\n"), None);

        // Unclosed quotes report the line they opened on
        assert_eq!(unclosed_quote("\"a,b\n"), Some(1));
        assert_eq!(unclosed_quote("x,y\nz,\"a\nb\nc\n"), Some(2));
        assert_eq!(unclosed_quote("x\r\n\"a\r\n"), Some(2));
        assert_eq!(unclosed_quote("\"a\"\"\n"), Some(1));
    }

    #[test]
    fn test_parse_pos() {
        // The empty string is an error
        assert!(parse_pos("".to_string()).is_err());

        // Zero is an error
        let res = parse_pos("0".to_string());
        assert!(res.is_err());
        assert_eq!(
            res.unwrap_err().to_string(),
            r#"illegal list value: "0""#
        );

        let res = parse_pos("0-1".to_string());
        assert!(res.is_err());
        assert_eq!(
            res.unwrap_err().to_string(),
            r#"illegal list value: "0""#
        );

        // A leading "+" is an error
        let res = parse_pos("+1".to_string());
        assert!(res.is_err());
        assert_eq!(
            res.unwrap_err().to_string(),
            r#"illegal list value: "+1""#,
        );

        let res = parse_pos("+1-2".to_string());
        assert!(res.is_err());
        assert_eq!(
            res.unwrap_err().to_string(),
            r#"illegal list value: "+1-2""#,
        );

        let res = parse_pos("1-+2".to_string());
        assert!(res.is_err());
        assert_eq!(
            res.unwrap_err().to_string(),
            r#"illegal list value: "1-+2""#,
        );

        // Any non-number is an error
        let res = parse_pos("a".to_string());
        assert!(res.is_err());
        assert_eq!(
            res.unwrap_err().to_string(),
            r#"illegal list value: "a""#
        );

        let res = parse_pos("1,a".to_string());
        assert!(res.is_err());
        assert_eq!(
            res.unwrap_err().to_string(),
            r#"illegal list value: "a""#
        );

        let res = parse_pos("1-a".to_string());
        assert!(res.is_err());
        assert_eq!(
            res.unwrap_err().to_string(),
            r#"illegal list value: "1-a""#,
        );

        let res = parse_pos("a-1".to_string());
        assert!(res.is_err());
        assert_eq!(
            res.unwrap_err().to_string(),
            r#"illegal list value: "a-1""#,
        );

        // Wonky ranges
        let res = parse_pos("-".to_string());
        assert!(res.is_err());
        assert_eq!(
            res.unwrap_err().to_string(),
            r#"illegal list value: "-""#
        );

        let res = parse_pos("0-".to_string());
        assert!(res.is_err());

        let res = parse_pos("-0".to_string());
        assert!(res.is_err());

        let res = parse_pos("+1-".to_string());
        assert!(res.is_err());

        let res = parse_pos("--1".to_string());
        assert!(res.is_err());

        let res = parse_pos(",".to_string());
        assert!(res.is_err());

        let res = parse_pos("1,".to_string());
        assert!(res.is_err());

        let res = parse_pos("1-1-1".to_string());
        assert!(res.is_err());

        let res = parse_pos("1-1-a".to_string());
        assert!(res.is_err());

        // First number must be less than second
        let res = parse_pos("1-1".to_string());
        assert!(res.is_err());
        assert_eq!(
            res.unwrap_err().to_string(),
            "First number in range (1) must be lower than second number (1)"
        );

        let res = parse_pos("2-1".to_string());
        assert!(res.is_err());
        assert_eq!(
            res.unwrap_err().to_string(),
            "First number in range (2) must be lower than second number (1)"
        );

        // All the following are acceptable
        // Open-ended ranges: "N-" is N to the end, "-M" is 1 through M
        let res = parse_pos("1-".to_string());
        assert_eq!(res.unwrap(), vec![0..usize::MAX]);

        let res = parse_pos("3-".to_string());
        assert_eq!(res.unwrap(), vec![2..usize::MAX]);

        let res = parse_pos("-3".to_string());
        assert_eq!(res.unwrap(), vec![0..3]);

        let res = parse_pos("-1".to_string());
        assert_eq!(res.unwrap(), vec![0..1]);

        let res = parse_pos("-2,4-".to_string());
        assert_eq!(res.unwrap(), vec![0..2, 3..usize::MAX]);

        let res = parse_pos("1".to_string());
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), vec![0..1]);

        let res = parse_pos("01".to_string());
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), vec![0..1]);

        let res = parse_pos("1,3".to_string());
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), vec![0..1, 2..3]);

        let res = parse_pos("001,0003".to_string());
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), vec![0..1, 2..3]);

        let res = parse_pos("1-3".to_string());
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), vec![0..3]);

        let res = parse_pos("0001-03".to_string());
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), vec![0..3]);

        let res = parse_pos("1,7,3-5".to_string());
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), vec![0..1, 6..7, 2..5]);

        let res = parse_pos("15,19-20".to_string());
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), vec![14..15, 18..20]);
    }

    #[test]
    fn test_write_csv_record() {
        let write = |fields: &[&[u8]], delim: u8| -> String {
            let mut out = vec![];
            write_csv_record(&mut out, fields, delim).unwrap();
            String::from_utf8(out).unwrap()
        };
        assert_eq!(write(&[], b','), "\n");
        assert_eq!(write(&[b""], b','), "\n");
        assert_eq!(write(&[b"a", b"b"], b','), "a,b\n");
        assert_eq!(write(&[b"a,b", b"c"], b','), "\"a,b\",c\n");
        assert_eq!(write(&[b"a,b"], b'\t'), "a,b\n");
        assert_eq!(write(&[b"a\tb"], b'\t'), "\"a\tb\"\n");
        assert_eq!(write(&[br#"say "hi""#], b','), "\"say \"\"hi\"\"\"\n");
        assert_eq!(write(&[b"\""], b','), "\"\"\"\"\n");
        assert_eq!(write(&[b"x\ny"], b','), "\"x\ny\"\n");
        assert_eq!(write(&[b"x\ry"], b','), "\"x\ry\"\n");
    }

    #[test]
    fn test_select() {
        let items = ['a', 'b', 'c'];
        let sel = |pos: &[std::ops::Range<usize>]| -> String {
            select(&items, pos).collect()
        };
        assert_eq!(sel(&[0..1]), "a");
        assert_eq!(sel(&[1..usize::MAX]), "bc");
        assert_eq!(sel(&[0..usize::MAX]), "abc");
        assert_eq!(sel(&[5..usize::MAX]), "");
        assert_eq!(sel(&[2..3, 0..2]), "cab");
        assert_eq!(sel(&[2..9]), "c");
        assert_eq!(sel(&[]), "");
    }

    #[test]
    fn test_extract_fields() {
        let rec: Vec<&[u8]> = vec![b"Captain", b"Sham", b"12345"];
        let fields = |pos: &[std::ops::Range<usize>]| -> Vec<String> {
            extract_fields(&rec, pos)
                .iter()
                .map(|f| String::from_utf8_lossy(f).into_owned())
                .collect()
        };
        assert_eq!(fields(&[0..1]), &["Captain"]);
        assert_eq!(fields(&[1..2]), &["Sham"]);
        assert_eq!(fields(&[0..1, 2..3]), &["Captain", "12345"]);
        assert_eq!(fields(&[0..1, 3..4]), &["Captain"]);
        assert_eq!(fields(&[1..2, 0..1]), &["Sham", "Captain"]);

        // Fields need not be valid UTF-8
        let latin1: Vec<&[u8]> = vec![b"caf\xe9", b"x"];
        assert_eq!(extract_fields(&latin1, &[0..1]), vec![&b"caf\xe9"[..]]);
    }

    #[test]
    fn test_extract_chars() {
        assert_eq!(extract_chars("", &[0..1]), "".to_string());
        assert_eq!(extract_chars("ábc", &[0..1]), "á".to_string());
        assert_eq!(extract_chars("ábc", &[0..1, 2..3]), "ác".to_string());
        assert_eq!(extract_chars("ábc", &[0..3]), "ábc".to_string());
        assert_eq!(extract_chars("ábc", &[2..3, 1..2]), "cb".to_string());
        assert_eq!(
            extract_chars("ábc", &[0..1, 1..2, 4..5]),
            "áb".to_string()
        );
    }

    #[test]
    fn test_extract_bytes() {
        assert_eq!(extract_bytes("ábc".as_bytes(), &[0..1]), "�".to_string());
        assert_eq!(extract_bytes("ábc".as_bytes(), &[0..2]), "á".to_string());
        assert_eq!(extract_bytes("ábc".as_bytes(), &[0..3]), "áb".to_string());
        assert_eq!(extract_bytes("ábc".as_bytes(), &[0..4]), "ábc".to_string());
        assert_eq!(extract_bytes("ábc".as_bytes(), &[3..4, 2..3]), "cb".to_string());
        assert_eq!(extract_bytes("ábc".as_bytes(), &[0..2, 5..6]), "á".to_string());

        // Input need not be valid UTF-8
        assert_eq!(extract_bytes(b"caf\xe9", &[0..3]), "caf".to_string());
    }

    #[test]
    fn test_parse_delimiter() {
        let res = parse_delimiter("-d", "");
        assert!(res.is_err());

        let res = parse_delimiter("-d", ",,");
        assert!(res.is_err());
        assert_eq!(
            res.unwrap_err().to_string(),
            r#"-d ",," must be a single byte"#
        );

        let res = parse_delimiter("-d", ",");
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), b',');

        let res = parse_delimiter("-d", "\t");
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), b'\t');
    }
}
