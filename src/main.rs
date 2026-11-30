//! `gs1` command-line tool. See `gs1 help`.

use gs1_toolkit::{check_digit, date, element, sscc};
use std::process::ExitCode;

const USAGE: &str = "gs1 - GS1 check digits, SSCC and GS1-128 element strings

USAGE:
  gs1 check <code>...                  Validate GTIN-8/12/13/14 or SSCC-18 codes
  gs1 check-digit <digits>...          Add the check digit to each code body
  gs1 sscc --prefix <digits> --serial <n> [--ext <0-9>] [--count <n>]
                                       Build one or more SSCC-18 codes
  gs1 parse [--ref-year <yyyy>] <data>...
                                       Parse element strings and show them
  gs1 build [--ref-year <yyyy>] <AI=value>...
                                       Build an element string
  gs1 demo                             Run the demo on the built-in sample data
  gs1 help                             Show this text

DATA FORMS:
  (01)12000000000012(10)LOT-1          human-readable form with AIs in brackets
  ]C10112000000000012<GS>10LOT-1       raw form; write FNC1 as <GS> or the 0x1D byte

EXIT CODES: 0 = all valid, 1 = invalid data found, 2 = usage error
";

/// Sample data built into the binary so that the demo runs from any folder.
const SAMPLES: &str = include_str!("../samples/labels.txt");

/// The demo uses a fixed reference year so that its output never changes.
const DEMO_REF_YEAR: u32 = 2026;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(args) {
        Ok(code) => ExitCode::from(code),
        Err(msg) => {
            eprintln!("error: {}", msg);
            eprintln!("Run 'gs1 help' for usage.");
            ExitCode::from(2)
        }
    }
}

/// Remove "--name value" from `args` and return the value.
fn take_opt(args: &mut Vec<String>, name: &str) -> Result<Option<String>, String> {
    let pos = match args.iter().position(|a| a == name) {
        Some(p) => p,
        None => return Ok(None),
    };
    if pos + 1 >= args.len() {
        return Err(format!("{} needs a value", name));
    }
    let value = args.remove(pos + 1);
    args.remove(pos);
    Ok(Some(value))
}

/// Parse a number option, or return the default when it is not given.
fn num_opt(args: &mut Vec<String>, name: &str, default: Option<u64>) -> Result<u64, String> {
    match take_opt(args, name)? {
        Some(v) => v
            .parse::<u64>()
            .map_err(|_| format!("{} must be a whole number, found '{}'", name, v)),
        None => match default {
            Some(d) => Ok(d),
            None => Err(format!("{} is required", name)),
        },
    }
}

/// Read --ref-year, or use the current year.
fn ref_year_opt(args: &mut Vec<String>) -> Result<u32, String> {
    match take_opt(args, "--ref-year")? {
        Some(v) => match v.parse::<u32>() {
            Ok(y) if (1000..=9999).contains(&y) => Ok(y),
            _ => Err(format!("--ref-year must be a 4-digit year, found '{}'", v)),
        },
        None => Ok(date::current_year()),
    }
}

/// Stop on an option that no command uses.
fn no_unknown_opts(args: &[String]) -> Result<(), String> {
    for a in args {
        if a.starts_with("--") {
            return Err(format!("unknown option '{}'", a));
        }
    }
    Ok(())
}

fn run(mut args: Vec<String>) -> Result<u8, String> {
    if args.is_empty() {
        print!("{}", USAGE);
        return Ok(0);
    }
    let cmd = args.remove(0);
    match cmd.as_str() {
        "help" | "-h" | "--help" => {
            print!("{}", USAGE);
            Ok(0)
        }
        "check" => cmd_check(&args),
        "check-digit" => cmd_check_digit(&args),
        "sscc" => cmd_sscc(args),
        "parse" => {
            let ref_year = ref_year_opt(&mut args)?;
            no_unknown_opts(&args)?;
            if args.is_empty() {
                return Err("parse needs at least one element string".to_string());
            }
            let mut bad = false;
            for input in &args {
                if !print_parse(input, ref_year) {
                    bad = true;
                }
            }
            Ok(if bad { 1 } else { 0 })
        }
        "build" => {
            let ref_year = ref_year_opt(&mut args)?;
            no_unknown_opts(&args)?;
            cmd_build(&args, ref_year)
        }
        "demo" => cmd_demo(),
        other => Err(format!("unknown command '{}'", other)),
    }
}

fn cmd_check(codes: &[String]) -> Result<u8, String> {
    no_unknown_opts(codes)?;
    if codes.is_empty() {
        return Err("check needs at least one code".to_string());
    }
    let mut bad = false;
    for code in codes {
        match check_digit::validate(code) {
            Ok(name) => println!("{}  {}  OK", code, name),
            Err(e) => {
                println!("{}  INVALID  {}", code, e);
                bad = true;
            }
        }
    }
    Ok(if bad { 1 } else { 0 })
}

fn cmd_check_digit(bodies: &[String]) -> Result<u8, String> {
    no_unknown_opts(bodies)?;
    if bodies.is_empty() {
        return Err("check-digit needs at least one code body".to_string());
    }
    for body in bodies {
        println!("{}", check_digit::append(body)?);
    }
    Ok(0)
}

fn cmd_sscc(mut args: Vec<String>) -> Result<u8, String> {
    let prefix = match take_opt(&mut args, "--prefix")? {
        Some(p) => p,
        None => return Err("--prefix is required".to_string()),
    };
    let serial = num_opt(&mut args, "--serial", None)?;
    let ext = num_opt(&mut args, "--ext", Some(0))?;
    let count = num_opt(&mut args, "--count", Some(1))?;
    if !args.is_empty() {
        return Err(format!("unexpected argument '{}'", args[0]));
    }
    if ext > 9 {
        return Err(format!("--ext must be 0-9, found {}", ext));
    }
    if count == 0 || count > 10_000 {
        return Err("--count must be 1 to 10000".to_string());
    }
    for code in sscc::build_range(ext as u8, &prefix, serial, count)? {
        println!("{}", code);
    }
    Ok(0)
}

fn cmd_build(args: &[String], ref_year: u32) -> Result<u8, String> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for a in args {
        match a.split_once('=') {
            Some((ai, value)) => pairs.push((ai.to_string(), value.to_string())),
            None => return Err(format!("'{}' is not in the form AI=value", a)),
        }
    }
    match element::build(&pairs, ref_year) {
        Ok(b) => {
            println!("HRI:  {}", b.hri);
            println!("Raw:  {}", b.raw_display());
            println!("Scan: ]C1{}", b.raw_display());
            Ok(0)
        }
        Err(e) => {
            println!("INVALID  {}", e);
            Ok(1)
        }
    }
}

/// Parse one input and print the result. Return true when the input is valid.
fn print_parse(input: &str, ref_year: u32) -> bool {
    println!("Input: {}", element::show_gs(input));
    match element::parse(input, ref_year) {
        Ok(elements) => {
            for e in &elements {
                println!("  {}", element::describe(e, ref_year));
            }
            true
        }
        Err(e) => {
            println!("  ERROR: {}", e);
            false
        }
    }
}

fn cmd_demo() -> Result<u8, String> {
    println!("== GS1 toolkit demo (synthetic data, reference year {}) ==", DEMO_REF_YEAR);
    println!();
    println!("-- Check digits --");
    for code in ["20000011", "200000000011", "2000000000015", "12000000000012", "2000000000016"] {
        match check_digit::validate(code) {
            Ok(name) => println!("{}  {}  OK", code, name),
            Err(e) => println!("{}  INVALID  {}", code, e),
        }
    }
    println!();
    println!("-- SSCC builder (extension 0, prefix 0200000, serials 1-3) --");
    for code in sscc::build_range(0, "0200000", 1, 3)? {
        println!("{}", code);
    }
    println!();
    println!("-- Parse sample labels --");
    for line in SAMPLES.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        print_parse(line, DEMO_REF_YEAR);
    }
    println!();
    println!("-- Build an element string --");
    let pairs = vec![
        ("01".to_string(), "12000000000012".to_string()),
        ("10".to_string(), "DEMO-LOT-1001".to_string()),
        ("17".to_string(), "271130".to_string()),
        ("21".to_string(), "DEMO-SN-0042".to_string()),
    ];
    let b = element::build(&pairs, DEMO_REF_YEAR)?;
    println!("HRI:  {}", b.hri);
    println!("Raw:  {}", b.raw_display());
    Ok(0)
}
