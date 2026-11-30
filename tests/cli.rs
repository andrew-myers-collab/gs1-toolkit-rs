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
