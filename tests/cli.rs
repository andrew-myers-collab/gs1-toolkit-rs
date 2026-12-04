//! Integration tests: run the `gs1` binary and check its output and exit code.

use std::process::Command;

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn gs1(args: &[&str]) -> Out {
    let output = Command::new(env!("CARGO_BIN_EXE_gs1"))
        .args(args)
        .output()
        .expect("failed to start the gs1 binary");
    Out {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        stderr: String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n"),
    }
}

#[test]
fn help_exits_zero() {
    let o = gs1(&["help"]);
    assert_eq!(o.code, 0);
    assert!(o.stdout.contains("USAGE:"));
}

#[test]
fn check_valid_codes() {
    let o = gs1(&["check", "20000011", "2000000000015", "002000000000000011"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(o.stdout.contains("20000011  GTIN-8  OK"));
    assert!(o.stdout.contains("2000000000015  GTIN-13  OK"));
    assert!(o.stdout.contains("002000000000000011  SSCC-18  OK"));
}

#[test]
fn check_invalid_code_exits_one() {
    let o = gs1(&["check", "2000000000016"]);
    assert_eq!(o.code, 1);
    assert!(o.stdout.contains("INVALID"));
    assert!(o.stdout.contains("expected 5"));
}

#[test]
fn check_digit_appends() {
    let o = gs1(&["check-digit", "1200000000001", "2000001"]);
    assert_eq!(o.code, 0);
    assert_eq!(o.stdout, "12000000000012\n20000011\n");
}

#[test]
fn sscc_builds_range() {
    let o = gs1(&["sscc", "--prefix", "0200000", "--serial", "1", "--count", "3"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        o.stdout,
        "002000000000000011\n002000000000000028\n002000000000000035\n"
    );
}

#[test]
fn sscc_with_extension() {
    let o = gs1(&["sscc", "--ext", "3", "--prefix", "0200000", "--serial", "123456789"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(o.stdout, "302000001234567890\n");
}

#[test]
fn sscc_missing_prefix_is_usage_error() {
    let o = gs1(&["sscc", "--serial", "1"]);
    assert_eq!(o.code, 2);
    assert!(o.stderr.contains("--prefix is required"));
}

#[test]
fn parse_hri_human_readable() {
    let o = gs1(&[
        "parse",
        "--ref-year",
        "2026",
        "(01)12000000000012(17)271130(10)LOT-1(3102)001250",
    ]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(o.stdout.contains("(01) GTIN: 12000000000012 -> indicator 1, check digit 2 OK"));
    assert!(o.stdout.contains("(17) USE BY OR EXPIRY: 271130 -> 2027-11-30"));
    assert!(o.stdout.contains("(10) BATCH/LOT: LOT-1"));
    assert!(o.stdout.contains("(3102) NET WEIGHT (kg): 001250 -> 12.50 kg"));
}

#[test]
fn parse_raw_with_gs_text() {
    let o = gs1(&["parse", "--ref-year", "2026", "]C10112000000000012<GS>10LOT-1<GS>3724"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(o.stdout.contains("(10) BATCH/LOT: LOT-1"));
    assert!(o.stdout.contains("(37) COUNT: 24 -> 24 units"));
}

#[test]
fn parse_bad_date_exits_one() {
    let o = gs1(&["parse", "--ref-year", "2026", "(17)270230"]);
    assert_eq!(o.code, 1);
    assert!(o.stdout.contains("ERROR"));
    assert!(o.stdout.contains("2027-02 has 28 days"));
}

#[test]
fn build_places_fnc1() {
    let o = gs1(&[
        "build",
        "--ref-year",
        "2026",
        "01=12000000000012",
        "10=LOT-1",
        "17=271130",
    ]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(o.stdout.contains("HRI:  (01)12000000000012(10)LOT-1(17)271130"));
    assert!(o.stdout.contains("Raw:  011200000000001210LOT-1<GS>17271130"));
}

#[test]
fn build_invalid_exits_one() {
    let o = gs1(&["build", "01=12000000000013"]);
    assert_eq!(o.code, 1);
    assert!(o.stdout.contains("wrong check digit"));
}

#[test]
fn unknown_command_is_usage_error() {
    let o = gs1(&["frobnicate"]);
    assert_eq!(o.code, 2);
    assert!(o.stderr.contains("unknown command"));
}

#[test]
fn demo_runs() {
    let o = gs1(&["demo"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.contains("-- Check digits --"));
    assert!(o.stdout.contains("002000000000000035"));
    assert!(o.stdout.contains("(21) SERIAL: DEMO-SN-0001"));
    assert!(o.stdout.contains("(15) BEST BEFORE or BEST BY: 270600 -> 2027-06 (day not given, last day 30)"));
    assert!(o.stdout.contains("ERROR"));
    assert!(o.stdout.contains("HRI:  (01)12000000000012(10)DEMO-LOT-1001(17)271130(21)DEMO-SN-0042"));
}

// ---- Feature round 2 ----

const BATCH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/samples/batch.txt");

/// A path in the temp folder that is unique to this test process.
fn temp_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("gs1-test-{}-{}", std::process::id(), name))
}

#[test]
fn parse_new_ais() {
    let o = gs1(&[
        "parse",
        "--ref-year",
        "2026",
        "(00)002000000000000011(02)12000000000012(37)24(3301)012345(410)0200000000011(420)90210",
    ]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(o.stdout.contains("(02) CONTENT: 12000000000012 -> indicator 1, check digit 2 OK"));
    assert!(o.stdout.contains("(3301) GROSS WEIGHT (kg): 012345 -> 1234.5 kg"));
    assert!(o.stdout.contains("(410) SHIP TO LOC: 0200000000011 -> GLN, check digit 1 OK"));
    assert!(o.stdout.contains("(420) SHIP TO POST: 90210"));
}

#[test]
fn parse_rules_flag_reports_broken_rules() {
    // Without --rules the old behavior stays: each AI is checked on its own.
    let o = gs1(&["parse", "--ref-year", "2026", "(01)12000000000012(37)24"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(!o.stdout.contains("RULE"));
    let o = gs1(&["parse", "--rules", "--ref-year", "2026", "(01)12000000000012(37)24"]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert!(o.stdout.contains("  RULE: AI (37) COUNT requires AI (02)\n"), "{}", o.stdout);
}

#[test]
fn parse_json_output() {
    let o = gs1(&["parse", "--json", "--ref-year", "2026", "(10)LOT-1", "(01)12000000000013"]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert!(o.stdout.starts_with("[{\"line\":1,\"input\":\"(10)LOT-1\",\"valid\":true,"), "{}", o.stdout);
    assert!(o.stdout.contains("{\"ai\":\"10\",\"title\":\"BATCH/LOT\",\"value\":\"LOT-1\""), "{}", o.stdout);
    assert!(o.stdout.contains("{\"line\":2,\"input\":\"(01)12000000000013\",\"valid\":false,\"elements\":[]"), "{}", o.stdout);
    assert!(o.stdout.ends_with("]\n"), "{}", o.stdout);
}

#[test]
fn validate_batch_file() {
    let o = gs1(&["validate", "--ref-year", "2026", BATCH]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert!(o.stdout.contains("line   6  OK       (00)002000000000000011"), "{}", o.stdout);
    assert!(o.stdout.contains("line  15  INVALID  (00)002000000000000028(02)12000000000012\n          RULE: AI (02) CONTENT requires AI (37)\n"), "{}", o.stdout);
    assert!(o.stdout.contains("          ERROR: AI (414) LOC No.: '0200000000012' has a wrong check digit; expected 1\n"), "{}", o.stdout);
    assert!(o.stdout.contains("          RULE: AI (01) and AI (02) must not be used together\n"), "{}", o.stdout);
    assert!(o.stdout.ends_with("Summary: 7 lines, 3 valid, 4 invalid\n"), "{}", o.stdout);
}

#[test]
fn validate_without_rules() {
    let o = gs1(&["validate", "--no-rules", "--ref-year", "2026", BATCH]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert!(o.stdout.ends_with("Summary: 7 lines, 6 valid, 1 invalid\n"), "{}", o.stdout);
}

#[test]
fn validate_json() {
    let o = gs1(&["validate", "--json", "--ref-year", "2026", BATCH]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert!(o.stdout.starts_with("{\"file\":"), "{}", o.stdout);
    assert!(o.stdout.contains("\"summary\":{\"lines\":7,\"valid\":3,\"invalid\":4}"), "{}", o.stdout);
    assert!(o.stdout.contains("{\"line\":12,\"input\":\"]C101120000000000292001241DEMO-CP-77<GS>21DEMO-SN-0001\",\"valid\":true,"), "{}", o.stdout);
}

#[test]
fn validate_clean_file_exits_zero() {
    let p = temp_path("clean.txt");
    std::fs::write(&p, "# ok\n(00)002000000000000011\n(01)12000000000012(10)A\n").unwrap();
    let o = gs1(&["validate", p.to_str().unwrap()]);
    let _ = std::fs::remove_file(&p);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(o.stdout.ends_with("Summary: 2 lines, 2 valid, 0 invalid\n"), "{}", o.stdout);
}

#[test]
fn validate_usage_errors_exit_two() {
    let o = gs1(&["validate", "no-such-file-for-gs1-test.txt"]);
    assert_eq!(o.code, 2);
    assert!(o.stderr.contains("cannot read"), "{}", o.stderr);
    let o = gs1(&["validate"]);
    assert_eq!(o.code, 2);
    let p = temp_path("empty.txt");
    std::fs::write(&p, "# only a comment\n\n").unwrap();
    let o = gs1(&["validate", p.to_str().unwrap()]);
    let _ = std::fs::remove_file(&p);
    assert_eq!(o.code, 2);
    assert!(o.stderr.contains("no data lines"), "{}", o.stderr);
}

#[test]
fn dl_build_and_parse() {
    let o = gs1(&["dl", "build", "--ref-year", "2026", "01=12000000000012", "10=LOT-1", "17=271130"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(o.stdout, "https://id.example.com/01/12000000000012/10/LOT-1?17=271130\n");

    let o = gs1(&["dl", "parse", "--ref-year", "2026", "https://id.example.com/01/12000000000012/10/LOT-1?17=271130"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(o.stdout.contains("  (10) BATCH/LOT: LOT-1\n"), "{}", o.stdout);
    assert!(o.stdout.contains("  (17) USE BY OR EXPIRY: 271130 -> 2027-11-30\n"), "{}", o.stdout);
    assert!(o.stdout.contains("  HRI: (01)12000000000012(10)LOT-1(17)271130\n"), "{}", o.stdout);
}

#[test]
fn dl_errors_and_json() {
    let o = gs1(&["dl", "build", "10=LOT-1"]);
    assert_eq!(o.code, 1);
    assert!(o.stdout.contains("needs a primary key"), "{}", o.stdout);
    let o = gs1(&["dl", "parse", "--json", "https://id.example.com/01/12000000000013"]);
    assert_eq!(o.code, 1);
    assert!(o.stdout.starts_with("[{\"line\":1,"), "{}", o.stdout);
    assert!(o.stdout.contains("\"valid\":false"), "{}", o.stdout);
    let o = gs1(&["dl", "frob"]);
    assert_eq!(o.code, 2);
}

#[test]
fn barcode_svg_to_stdout() {
    let o = gs1(&["barcode", "--ref-year", "2026", "01=12000000000012", "10=AB"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""), "{}", o.stdout);
    assert!(o.stdout.contains(">(01)12000000000012(10)AB</text>"), "{}", o.stdout);
    assert!(o.stdout.ends_with("</svg>\n"));
}

#[test]
fn barcode_svg_to_file() {
    let p = temp_path("label.svg");
    let o = gs1(&["barcode", "--out", p.to_str().unwrap(), "00=002000000000000011"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.contains("(14 symbols): (00)002000000000000011"), "{}", o.stdout);
    let svg = std::fs::read_to_string(&p).unwrap();
    let _ = std::fs::remove_file(&p);
    assert!(svg.starts_with("<svg "));
    // 1 background rectangle + 3 bars x 13 symbols + 4 stop bars.
    assert_eq!(svg.matches("<rect ").count(), 1 + 43);
}

#[test]
fn barcode_invalid_exits_one() {
    let o = gs1(&["barcode", "01=12000000000013"]);
    assert_eq!(o.code, 1);
    assert!(o.stdout.contains("wrong check digit"));
}

#[test]
fn demo_shows_new_sections() {
    let o = gs1(&["demo"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.contains("  RULE: AI (37) COUNT requires AI (02)\n"));
    assert!(o.stdout.contains(
        "URI:  https://id.example.com/01/12000000000012/10/DEMO-LOT-1001/21/DEMO-SN-0042?17=271130\n"
    ));
    assert!(o.stdout.contains("Back: (01)12000000000012(10)DEMO-LOT-1001(21)DEMO-SN-0042(17)271130\n"));
    assert!(o.stdout.contains("Symbols: 105 102 1 12 0 0 0 0 0 12 10 100 36 37 45 47 13 44 47 52 13 99 10 1 102 17 27 11 30 21 100 36 37 45 47 13 51 46 13 99 0 42 90 106\n"));
    assert!(o.stdout.contains("Modules: 486\n"));
    assert!(o.stdout.ends_with("Summary: 7 lines, 3 valid, 4 invalid\n"));
}

// ---- Upgrade round 1 ----

#[test]
fn cli_escapes_in_validate_parse_and_dl_build() {
    let p = temp_path("escaped.txt");
    std::fs::write(&p, "(01)12000000000012(10)LOT\\(1\\)\n").unwrap();
    let o = gs1(&["validate", "--ref-year", "2026", p.to_str().unwrap()]);
    let _ = std::fs::remove_file(&p);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(o.stdout.contains("line   1  OK       (01)12000000000012(10)LOT\\(1\\)\n"), "{}", o.stdout);
    assert!(o.stdout.ends_with("Summary: 1 lines, 1 valid, 0 invalid\n"), "{}", o.stdout);

    let o = gs1(&["parse", "--ref-year", "2026", "(01)12000000000012(10)LOT\\(1\\)"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(o.stdout.contains("  (10) BATCH/LOT: LOT(1)\n"), "{}", o.stdout);

    let o = gs1(&["dl", "build", "--ref-year", "2026", "01=12000000000012", "10=LOT\\(1\\)"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(o.stdout, "https://id.example.com/01/12000000000012/10/LOT%281%29\n");
    let o = gs1(&["dl", "build", "01=12000000000012", "10=LOT\\x"]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert!(o.stdout.contains("bad escape at position 3"), "{}", o.stdout);
}

#[test]
fn cli_decode_symbols_exit_codes() {
    let demo = "105 102 1 12 0 0 0 0 0 12 10 100 36 37 45 47 13 44 47 52 13 99 10 1 102 17 27 11 30 21 100 36 37 45 47 13 51 46 13 99 0 42 90 106";
    let o = gs1(&["decode-symbols", "--ref-year", "2026", demo]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    assert!(
        o.stdout.starts_with("HRI:  (01)12000000000012(10)DEMO-LOT-1001(17)271130(21)DEMO-SN-0042\n"),
        "{}",
        o.stdout
    );
    assert!(o.stdout.contains("Input: 011200000000001210DEMO-LOT-1001<GS>1727113021DEMO-SN-0042\n"), "{}", o.stdout);
    assert!(o.stdout.contains("  (17) USE BY OR EXPIRY: 271130 -> 2027-11-30\n"), "{}", o.stdout);

    // Separate arguments work too: 10AB.
    let o = gs1(&["decode-symbols", "105", "102", "10", "100", "33", "34", "5", "106"]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    assert!(o.stdout.starts_with("HRI:  (10)AB\n"), "{}", o.stdout);

    // Bad checksum: exit 1.
    let bad = demo.replace(" 90 106", " 91 106");
    let o = gs1(&["decode-symbols", &bad]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert!(o.stdout.contains("INVALID  check symbol is 91; expected 90"), "{}", o.stdout);

    // Usage errors: exit 2.
    let o = gs1(&["decode-symbols"]);
    assert_eq!(o.code, 2);
    let o = gs1(&["decode-symbols", "105 x 106"]);
    assert_eq!(o.code, 2);
    assert!(o.stderr.contains("'x' is not a symbol value"), "{}", o.stderr);
    let o = gs1(&["decode-symbols", "--frob", "105"]);
    assert_eq!(o.code, 2);
}

// ---- Upgrade round 2 ----

#[test]
fn cli_dl_qualifiers_22_and_254() {
    let o = gs1(&["dl", "build", "--ref-year", "2026", "10=LOT-1", "22=DEMO-CPV-1", "01=12000000000012"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(o.stdout, "https://id.example.com/01/12000000000012/22/DEMO-CPV-1/10/LOT-1\n");
    let o = gs1(&["dl", "build", "414=0200000000011", "254=DEMO-EXT-1"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(o.stdout, "https://id.example.com/414/0200000000011/254/DEMO-EXT-1\n");
    let o = gs1(&["dl", "parse", "https://id.example.com/414/0200000000011/254/DEMO-EXT-1"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(o.stdout.contains("  (254) GLN EXTENSION COMPONENT: DEMO-EXT-1\n"), "{}", o.stdout);
}

#[test]
fn cli_validate_csv_output() {
    let o = gs1(&["validate", "--csv", "--ref-year", "2026", BATCH]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert!(o.stdout.starts_with("line,status,ai_count,errors\n6,OK,7,\n"), "{}", o.stdout);
    assert!(o.stdout.contains("\n15,INVALID,2,AI (02) CONTENT requires AI (37)\n"), "{}", o.stdout);
    assert!(
        o.stdout.contains("\n17,INVALID,0,AI (414) LOC No.: '0200000000012' has a wrong check digit; expected 1\n"),
        "{}",
        o.stdout
    );
    assert_eq!(o.stdout.lines().count(), 8, "{}", o.stdout);
}

#[test]
fn cli_validate_csv_quotes_fields() {
    let p = temp_path("csv-quote.txt");
    let lot = format!("A,\"{}", "B".repeat(25));
    std::fs::write(&p, format!("(01)12000000000012(10){}\n", lot)).unwrap();
    let o = gs1(&["validate", "--csv", p.to_str().unwrap()]);
    let _ = std::fs::remove_file(&p);
    assert_eq!(o.code, 1, "{}", o.stdout);
    // The field has a comma and a quote: it is quoted and the quote is doubled.
    assert_eq!(
        o.stdout,
        format!(
            "line,status,ai_count,errors\n1,INVALID,0,\"AI (10) BATCH/LOT: value 'A,\"\"{}' has 28 characters; it must have 1 to 20\"\n",
            "B".repeat(25)
        )
    );
}

#[test]
fn cli_validate_json_and_csv_exits_two() {
    let o = gs1(&["validate", "--json", "--csv", BATCH]);
    assert_eq!(o.code, 2);
    assert!(o.stderr.contains("--json and --csv cannot be used together"), "{}", o.stderr);
    assert_eq!(o.stdout, "");
}

#[test]
fn cli_convert_hri_to_raw() {
    let o = gs1(&["convert", "--to", "raw", "--ref-year", "2026", "(01)12000000000012(10)LOT-1(17)271130"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(o.stdout, "011200000000001210LOT-1<GS>17271130\n");
}

#[test]
fn cli_convert_raw_to_hri() {
    let o = gs1(&["convert", "--to", "hri", "--ref-year", "2026", "]C10112000000000012<GS>10LOT-1<GS>3724"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(o.stdout, "(01)12000000000012(10)LOT-1(37)24\n");
}

#[test]
fn cli_convert_hri_to_dl() {
    let o = gs1(&["convert", "--to", "dl", "--ref-year", "2026", "(01)12000000000012(10)LOT-1(17)271130"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(o.stdout, "https://id.example.com/01/12000000000012/10/LOT-1?17=271130\n");
    let o = gs1(&["convert", "--to", "dl", "--base", "https://x.example/", "(01)12000000000012(21)S1"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(o.stdout, "https://x.example/01/12000000000012/21/S1\n");
}

#[test]
fn cli_convert_dl_to_hri() {
    let o = gs1(&[
        "convert",
        "--to",
        "hri",
        "--ref-year",
        "2026",
        "https://id.example.com/01/12000000000012/22/DEMO-CPV-1/10/LOT-1?17=271130",
    ]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(o.stdout, "(01)12000000000012(22)DEMO-CPV-1(10)LOT-1(17)271130\n");
}

#[test]
fn cli_convert_invalid_input_exits_one() {
    let o = gs1(&["convert", "--to", "raw", "(10)LOT-1", "(01)12000000000013"]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert_eq!(
        o.stdout,
        "10LOT-1\nINVALID  AI (01) GTIN: '12000000000013' has a wrong check digit; expected 2\n"
    );
    // No primary key for a Digital Link.
    let o = gs1(&["convert", "--to", "dl", "(10)LOT-1"]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert!(o.stdout.contains("needs a primary key"), "{}", o.stdout);
    // Usage errors exit 2.
    assert_eq!(gs1(&["convert", "(10)LOT-1"]).code, 2);
    assert_eq!(gs1(&["convert", "--to", "xml", "(10)LOT-1"]).code, 2);
    assert_eq!(gs1(&["convert", "--to", "raw"]).code, 2);
    assert_eq!(gs1(&["convert", "--to", "raw", "--base", "https://x.example", "(10)LOT-1"]).code, 2);
}
