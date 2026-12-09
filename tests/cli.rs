use anyhow::Result;
use assert_cmd::Command;
use predicates::prelude::*;
use pretty_assertions::assert_eq;
use rand::{distributions::Alphanumeric, Rng};
use std::fs;

const PRG: &str = "cutr";
const CSV: &str = "tests/inputs/movies1.csv";
const TSV: &str = "tests/inputs/movies1.tsv";
const BOOKS: &str = "tests/inputs/books.tsv";

// --------------------------------------------------
fn random_string() -> String {
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(7)
        .map(char::from)
        .collect()
}

// --------------------------------------------------
fn gen_bad_file() -> String {
    loop {
        let filename = random_string();
        if fs::metadata(&filename).is_err() {
            return filename;
        }
    }
}

// --------------------------------------------------
#[test]
fn skips_bad_file() -> Result<()> {
    // The other files are still processed, but the exit status is failure.
    let bad = gen_bad_file();
    let expected = format!("{bad}: .* [(]os error 2[)]");
    Command::cargo_bin(PRG)?
        .args(["-f", "1", CSV, &bad, TSV])
        .assert()
        .failure()
        .stdout(predicate::str::ends_with("Les Misérables\n"))
        .stderr(predicate::str::is_match(expected)?);
    Ok(())
}

// --------------------------------------------------
#[test]
fn skips_directory() -> Result<()> {
    Command::cargo_bin(PRG)?
        .args(["-f", "1", "tests", TSV])
        .assert()
        .failure()
        .stdout(predicate::str::ends_with("Les Misérables\n"))
        .stderr(predicate::str::starts_with("tests: "));
    Ok(())
}

// --------------------------------------------------
#[test]
fn stops_quietly_on_broken_pipe() -> Result<()> {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command as StdCommand, Stdio};

    // Enough output that cutr is still writing when the reader goes away
    let input =
        std::env::temp_dir().join(format!("cutr-{}.tsv", random_string()));
    {
        let mut file = std::io::BufWriter::new(fs::File::create(&input)?);
        for _ in 0..200_000 {
            writeln!(file, "abcdef\tghi")?;
        }
    }

    for args in [["-f", "1"], ["-b", "1"], ["-c", "1"]] {
        let mut child = StdCommand::new(assert_cmd::cargo::cargo_bin(PRG))
            .args(args)
            .arg(&input)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        let mut first = String::new();
        BufReader::new(child.stdout.take().unwrap()).read_line(&mut first)?;
        // The pipe's read end is dropped here, like `| head -1`.

        let output = child.wait_with_output()?;
        assert!(output.status.success(), "{args:?}: {:?}", output.status);
        assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{args:?}");
        assert!(!first.is_empty());
    }

    fs::remove_file(&input)?;
    Ok(())
}

// --------------------------------------------------
fn dies(args: &[&str], expected: &str) -> Result<()> {
    Command::cargo_bin(PRG)?
        .args(args)
        .assert()
        .failure()
        .stderr(predicate::str::contains(expected));
    Ok(())
}

// --------------------------------------------------
#[test]
fn dies_not_enough_args() -> Result<()> {
    dies(
        &[CSV],
        "the following required arguments were not provided:\n  \
        <--fields <FIELDS>|--bytes <BYTES>|--chars <CHARS>>",
    )
}

// --------------------------------------------------
#[test]
fn dies_bad_digit_field() -> Result<()> {
    let bad = random_string();
    dies(
        &[CSV, "-f", &bad],
        &format!(r#"illegal list value: "{bad}""#),
    )
}

// --------------------------------------------------
#[test]
fn dies_bad_digit_bytes() -> Result<()> {
    let bad = random_string();
    dies(
        &[CSV, "-b", &bad],
        &format!(r#"illegal list value: "{bad}""#),
    )
}

// --------------------------------------------------
#[test]
fn dies_bad_digit_chars() -> Result<()> {
    let bad = random_string();
    dies(
        &[CSV, "-c", &bad],
        &format!(r#"illegal list value: "{bad}""#),
    )
}

// --------------------------------------------------
#[test]
fn dies_empty_delimiter() -> Result<()> {
    dies(
        &[CSV, "-f", "1", "-d", ""],
        r#"--delimiter "" must be a single byte"#,
    )
}

// --------------------------------------------------
#[test]
fn dies_bad_delimiter() -> Result<()> {
    dies(
        &[CSV, "-f", "1", "-d", ",,"],
        r#"--delimiter ",," must be a single byte"#,
    )
}

// --------------------------------------------------
#[test]
fn dies_bad_output_delimiter() -> Result<()> {
    dies(
        &[CSV, "-f", "1", "-o", ",,"],
        r#"--output-delimiter ",," must be a single byte"#,
    )
}

// --------------------------------------------------
#[test]
fn dies_chars_bytes_fields() -> Result<()> {
    Command::cargo_bin(PRG)?
        .args([CSV, "-c", "1", "-f", "1", "-b", "1"])
        .assert()
        .failure();
    Ok(())
}

// --------------------------------------------------
#[test]
fn dies_bytes_fields() -> Result<()> {
    Command::cargo_bin(PRG)?
        .args([CSV, "-f", "1", "-b", "1"])
        .assert()
        .failure();
    Ok(())
}

// --------------------------------------------------
#[test]
fn dies_chars_fields() -> Result<()> {
    Command::cargo_bin(PRG)?
        .args([CSV, "-c", "1", "-f", "1"])
        .assert()
        .failure();
    Ok(())
}

// --------------------------------------------------
#[test]
fn dies_chars_bytes() -> Result<()> {
    Command::cargo_bin(PRG)?
        .args([CSV, "-c", "1", "-b", "1"])
        .assert()
        .failure();
    Ok(())
}

// --------------------------------------------------
fn run(args: &[&str], expected_file: &str) -> Result<()> {
    let expected = fs::read_to_string(expected_file)?;
    let output = Command::cargo_bin(PRG)?.args(args).output().expect("fail");
    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("invalid UTF-8");
    assert_eq!(stdout, expected);
    Ok(())
}

// --------------------------------------------------
fn run_lossy(args: &[&str], expected_file: &str) -> Result<()> {
    let contents = fs::read(expected_file)?;
    let expected = String::from_utf8_lossy(&contents);
    let output = Command::cargo_bin(PRG)?.args(args).output().expect("fail");
    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("invalid UTF-8");
    assert_eq!(stdout, expected);
    Ok(())
}

// --------------------------------------------------
#[test]
fn tsv_f1() -> Result<()> {
    run(&[TSV, "-f", "1"], "tests/expected/movies1.tsv.f1.out")
}

// --------------------------------------------------
#[test]
fn tsv_f2() -> Result<()> {
    run(&[TSV, "-f", "2"], "tests/expected/movies1.tsv.f2.out")
}

// --------------------------------------------------
#[test]
fn tsv_f3() -> Result<()> {
    run(&[TSV, "-f", "3"], "tests/expected/movies1.tsv.f3.out")
}

// --------------------------------------------------
#[test]
fn tsv_f1_2() -> Result<()> {
    run(&[TSV, "-f", "1-2"], "tests/expected/movies1.tsv.f1-2.out")
}

// --------------------------------------------------
#[test]
fn tsv_f2_3() -> Result<()> {
    run(&[TSV, "-f", "2-3"], "tests/expected/movies1.tsv.f2-3.out")
}

// --------------------------------------------------
#[test]
fn tsv_f1_3() -> Result<()> {
    run(&[TSV, "-f", "1-3"], "tests/expected/movies1.tsv.f1-3.out")
}

// --------------------------------------------------
#[test]
fn csv_f1() -> Result<()> {
    run(
        &[CSV, "-f", "1", "-d", ","],
        "tests/expected/movies1.csv.f1.dcomma.out",
    )
}

// --------------------------------------------------
#[test]
fn csv_f2() -> Result<()> {
    run(
        &[CSV, "-f", "2", "-d", ","],
        "tests/expected/movies1.csv.f2.dcomma.out",
    )
}

// --------------------------------------------------
#[test]
fn csv_f3() -> Result<()> {
    run(
        &[CSV, "-f", "3", "-d", ","],
        "tests/expected/movies1.csv.f3.dcomma.out",
    )
}

// --------------------------------------------------
#[test]
fn csv_f1_2() -> Result<()> {
    run(
        &[CSV, "-f", "1-2", "-d", ","],
        "tests/expected/movies1.csv.f1-2.dcomma.out",
    )
}

// --------------------------------------------------
#[test]
fn csv_f2_3() -> Result<()> {
    run(
        &[CSV, "-f", "2-3", "-d", ","],
        "tests/expected/movies1.csv.f2-3.dcomma.out",
    )
}

// --------------------------------------------------
#[test]
fn csv_f1_3() -> Result<()> {
    run(
        &[CSV, "-f", "1-3", "-d", ","],
        "tests/expected/movies1.csv.f1-3.dcomma.out",
    )
}

// --------------------------------------------------
#[test]
fn tsv_b1() -> Result<()> {
    run(&[TSV, "-b", "1"], "tests/expected/movies1.tsv.b1.out")
}

// --------------------------------------------------
#[test]
fn tsv_b2() -> Result<()> {
    run(&[TSV, "-b", "2"], "tests/expected/movies1.tsv.b2.out")
}

// --------------------------------------------------
#[test]
fn tsv_b8() -> Result<()> {
    run_lossy(&[TSV, "-b", "8"], "tests/expected/movies1.tsv.b8.out")
}

// --------------------------------------------------
#[test]
fn tsv_b1_2() -> Result<()> {
    run(&[TSV, "-b", "1-2"], "tests/expected/movies1.tsv.b1-2.out")
}

// --------------------------------------------------
#[test]
fn tsv_b2_3() -> Result<()> {
    run(&[TSV, "-b", "2-3"], "tests/expected/movies1.tsv.b2-3.out")
}

// --------------------------------------------------
#[test]
fn tsv_b1_8() -> Result<()> {
    run_lossy(&[TSV, "-b", "1-8"], "tests/expected/movies1.tsv.b1-8.out")
}

// --------------------------------------------------
#[test]
fn tsv_c1() -> Result<()> {
    run(&[TSV, "-c", "1"], "tests/expected/movies1.tsv.c1.out")
}

// --------------------------------------------------
#[test]
fn tsv_c2() -> Result<()> {
    run(&[TSV, "-c", "2"], "tests/expected/movies1.tsv.c2.out")
}

// --------------------------------------------------
#[test]
fn tsv_c8() -> Result<()> {
    run(&[TSV, "-c", "8"], "tests/expected/movies1.tsv.c8.out")
}

// --------------------------------------------------
#[test]
fn tsv_c1_2() -> Result<()> {
    run(&[TSV, "-c", "1-2"], "tests/expected/movies1.tsv.c1-2.out")
}

// --------------------------------------------------
#[test]
fn tsv_c2_3() -> Result<()> {
    run(&[TSV, "-c", "2-3"], "tests/expected/movies1.tsv.c2-3.out")
}

// --------------------------------------------------
#[test]
fn tsv_c1_8() -> Result<()> {
    run(&[TSV, "-c", "1-8"], "tests/expected/movies1.tsv.c1-8.out")
}

// --------------------------------------------------
#[test]
fn repeated_value() -> Result<()> {
    run(&[BOOKS, "-c", "1,1"], "tests/expected/books.c1,1.out")
}

// --------------------------------------------------
#[test]
fn output_delimiter() -> Result<()> {
    run(
        &[TSV, "-o", ",", "-f", "1,2"],
        "tests/expected/output_delimiter.csv",
    )
}

// --------------------------------------------------
// With a tab delimiter, "--quotes auto" means quotes are ordinary
// characters: an unmatched leading quote must not swallow later lines,
// quotes must not merge lines, and fields are printed unchanged.
const QUOTES: &str = "tests/inputs/quotes.tsv";

#[test]
fn quotes_tsv_f1() -> Result<()> {
    run(&[QUOTES, "-f", "1"], "tests/expected/quotes.tsv.f1.out")
}

#[test]
fn quotes_tsv_f2() -> Result<()> {
    run(&[QUOTES, "-f", "2"], "tests/expected/quotes.tsv.f2.out")
}

#[test]
fn quotes_tsv_f1_3() -> Result<()> {
    run(&[QUOTES, "-f", "1-3"], "tests/expected/quotes.tsv.f1-3.out")
}

#[test]
fn quotes_tsv_off_is_auto() -> Result<()> {
    run(
        &[QUOTES, "--quotes", "off", "-f", "1-3"],
        "tests/expected/quotes.tsv.f1-3.out",
    )
}

// --------------------------------------------------
fn run_str(args: &[&str], expected: &str) -> Result<()> {
    Command::cargo_bin(PRG)?
        .args(args)
        .assert()
        .success()
        .stdout(expected.to_string());
    Ok(())
}

#[test]
fn quotes_on_tsv() -> Result<()> {
    // Quoted fields may contain the delimiter and line breaks.
    let quoted = "tests/inputs/quoted.tsv";
    run_str(&[quoted, "--quotes", "on", "-f", "2"], "c\nz\n")?;
    run_str(
        &[quoted, "--quotes", "on", "-f", "1"],
        "\"a\tb\"\n\"x\ny\"\n",
    )
}

#[test]
fn quotes_off_csv() -> Result<()> {
    run(
        &[
            "tests/inputs/books.csv",
            "-d",
            ",",
            "-f",
            "3",
            "--quotes",
            "off",
        ],
        "tests/expected/books.csv.f3.quotes-off.out",
    )
}

#[test]
fn ragged_rows() -> Result<()> {
    // Rows with different numbers of fields, as cut allows.
    Command::cargo_bin(PRG)?
        .args(["-f", "3"])
        .write_stdin("a\tb\tc\nd\te\nf\tg\th\n")
        .assert()
        .success()
        .stdout("c\n\nh\n");
    Ok(())
}

#[test]
fn dies_unclosed_quote() -> Result<()> {
    dies(
        &["tests/inputs/unclosed.csv", "-d", ",", "-f", "1"],
        "tests/inputs/unclosed.csv: unclosed quote starting on line 2",
    )
}

#[test]
fn dies_bad_quotes_value() -> Result<()> {
    dies(
        &[CSV, "-f", "1", "--quotes", "maybe"],
        "invalid value 'maybe' for '--quotes <MODE>'",
    )
}

// --------------------------------------------------
fn run_stdin(args: &[&str], input: &[u8], expected: &[u8]) -> Result<()> {
    Command::cargo_bin(PRG)?
        .args(args)
        .write_stdin(input)
        .assert()
        .success()
        .stdout(expected.to_vec());
    Ok(())
}

#[test]
fn keeps_blank_lines() -> Result<()> {
    run_stdin(&["-f", "2"], b"a\tb\n\nc\td\n", b"b\n\nd\n")
}

#[test]
fn not_utf8() -> Result<()> {
    // Latin-1 "caf\xe9" and "na\xefve"
    let input = b"caf\xe9\tna\xefve\n";
    run_stdin(&["-f", "2"], input, b"na\xefve\n")?;
    run_stdin(&["-b", "1-3"], input, b"caf\n")?;
    run_stdin(&["-c", "1-4"], input, "caf\u{FFFD}\n".as_bytes())?;
    run_stdin(&["-d", ",", "-f", "2"], b"caf\xe9,x\xef\n", b"x\xef\n")
}

#[test]
fn crlf_line_endings() -> Result<()> {
    let input = b"a\tb\r\nc\td\r\n";
    run_stdin(&["-f", "2"], input, b"b\nd\n")?;
    run_stdin(&["-c", "1"], input, b"a\nc\n")?;
    run_stdin(&["-d", ",", "-f", "2"], b"a,b\r\nc,d\r\n", b"b\nd\n")
}

#[test]
fn no_final_newline() -> Result<()> {
    run_stdin(&["-f", "2"], b"a\tb", b"b\n")
}

// --------------------------------------------------
// Open-ended ranges: "N-" is N through the end, "-M" is 1 through M
#[test]
fn open_ranges() -> Result<()> {
    for pos in ["2-", "-2", "-2,3-"] {
        for flag in ["f", "b", "c"] {
            run_lossy(
                &[TSV, &format!("-{flag}"), pos],
                &format!("tests/expected/movies1.tsv.{flag}{pos}.out"),
            )?;
        }
    }
    Ok(())
}

#[test]
fn open_range_csv() -> Result<()> {
    // With CSV quoting, a field containing the delimiter stays quoted.
    run_str(
        &["tests/inputs/books.csv", "-d", ",", "-f", "2-"],
        "Year,Title\n1865,La Confession de Claude\n\
        1952,Waiting for Godot\n1870,\"20,000 Leagues Under the Sea\"\n",
    )
}

#[test]
fn dies_bad_open_range() -> Result<()> {
    dies(&[TSV, "-f", "-"], r#"illegal list value: "-""#)?;
    dies(&[TSV, "-f", "0-"], r#"illegal list value: "0""#)?;
    dies(&[TSV, "-f", "-0"], r#"illegal list value: "0""#)
}

// --------------------------------------------------
// Lines without the delimiter are printed whole, as in cut, or skipped
// with -s/--only-delimited.
#[test]
fn no_delimiter_lines() -> Result<()> {
    for ext in ["tsv", "csv"] {
        let delim = if ext == "csv" { "," } else { "\t" };
        let input = format!("tests/inputs/nodelim.{ext}");
        for pos in ["1", "3"] {
            run(
                &[&input, "-d", delim, "-f", pos],
                &format!("tests/expected/nodelim.{ext}.f{pos}.out"),
            )?;
            run(
                &[&input, "-d", delim, "-s", "-f", pos],
                &format!("tests/expected/nodelim.{ext}.f{pos}.s.out"),
            )?;
            run(
                &[&input, "-d", delim, "--only-delimited", "-f", pos],
                &format!("tests/expected/nodelim.{ext}.f{pos}.s.out"),
            )?;
        }
    }
    Ok(())
}

#[test]
fn csv_missing_field_is_blank_line() -> Result<()> {
    // A row without the selected field prints an empty line, not "".
    run_stdin(&["-d", ",", "-f", "3"], b"a,b,c\nx,y\n", b"c\n\n")
}

#[test]
fn dies_only_delimited_without_fields() -> Result<()> {
    dies(
        &[TSV, "-s", "-b", "1"],
        "--only-delimited can only be used with --fields",
    )?;
    dies(
        &[TSV, "-s", "-c", "1"],
        "--only-delimited can only be used with --fields",
    )
}
