//! `gs1` command-line tool. See `gs1 help`.

use gs1_toolkit::{check_digit, code128, date, dl, element, report, sscc};
use std::process::ExitCode;

const USAGE: &str = "gs1 - GS1 check digits, SSCC and GS1-128 element strings

USAGE:
  gs1 check <code>...                  Validate GTIN-8/12/13/14 or SSCC-18 codes
  gs1 check-digit <digits>...          Add the check digit to each code body
  gs1 sscc --prefix <digits> --serial <n> [--ext <0-9>] [--count <n>]
                                       Build one or more SSCC-18 codes
  gs1 parse [--ref-year <yyyy>] [--rules] [--json] <data>...
                                       Parse element strings and show them
  gs1 build [--ref-year <yyyy>] <AI=value>...
                                       Build an element string
  gs1 validate [--ref-year <yyyy>] [--no-rules] [--json | --csv] <file>
                                       Check each line of a file and print a summary
  gs1 dl parse [--ref-year <yyyy>] [--json] <uri>...
                                       Parse GS1 Digital Link URIs
  gs1 dl build [--ref-year <yyyy>] [--base <uri>] <AI=value>...
                                       Build a GS1 Digital Link URI
  gs1 barcode [--ref-year <yyyy>] [--out <file.svg>] <AI=value>...
                                       Draw a GS1-128 barcode as SVG
  gs1 decode-symbols [--ref-year <yyyy>] \"<values>\"
                                       Decode Code 128 symbol values (as 'barcode' gives them)
  gs1 convert --to hri|raw|dl [--base <uri>] [--ref-year <yyyy>] <data>...
                                       Convert element strings or Digital Link URIs to another form
  gs1 demo                             Run the demo on the built-in sample data
  gs1 help                             Show this text

OPTIONS:
  --rules      also check AI association rules (for example, AI 02 requires AI 37)
  --no-rules   do not check association rules ('validate' checks them by default)
  --json       print JSON instead of text
  --csv        'validate' only: print CSV (line,status,ai_count,errors) instead of text

DATA FORMS:
  (01)12000000000012(10)LOT-1          human-readable form with AIs in brackets
  ]C10112000000000012<GS>10LOT-1       raw form; write FNC1 as <GS> or the 0x1D byte
  (10)LOT\\(1\\)                         in a bracket-form value, \\( \\) and \\\\ are literal ( ) and \\

EXIT CODES: 0 = all valid, 1 = invalid data found, 2 = usage or file error
";

/// Sample data built into the binary so that the demo runs from any folder.
const SAMPLES: &str = include_str!("../samples/labels.txt");
const BATCH_SAMPLE: &str = include_str!("../samples/batch.txt");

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

/// Remove every "--name" from `args`. Return true when it was there.
fn take_flag(args: &mut Vec<String>, name: &str) -> bool {
    let before = args.len();
    args.retain(|a| a != name);
    args.len() != before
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

/// Split "AI=value" arguments into pairs.
fn parse_pairs(args: &[String]) -> Result<Vec<(String, String)>, String> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for a in args {
        match a.split_once('=') {
            Some((ai, value)) => pairs.push((ai.to_string(), value.to_string())),
            None => return Err(format!("'{}' is not in the form AI=value", a)),
        }
    }
    Ok(pairs)
}

/// Exit code for a list of results.
fn exit_code(results: &[report::LineResult]) -> u8 {
    if results.iter().all(|r| r.is_valid()) {
        0
    } else {
        1
    }
}

/// Print a JSON array of results.
fn print_json_array(results: &[report::LineResult], ref_year: u32) {
    let parts: Vec<String> = results.iter().map(|r| r.to_json(ref_year)).collect();
    println!("[{}]", parts.join(","));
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
        "parse" => cmd_parse(args),
        "build" => {
            let ref_year = ref_year_opt(&mut args)?;
            no_unknown_opts(&args)?;
            cmd_build(&args, ref_year)
        }
        "validate" => cmd_validate(args),
        "dl" => cmd_dl(args),
        "barcode" => cmd_barcode(args),
        "decode-symbols" => cmd_decode_symbols(args),
        "convert" => cmd_convert(args),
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

fn cmd_parse(mut args: Vec<String>) -> Result<u8, String> {
    let ref_year = ref_year_opt(&mut args)?;
    let as_json = take_flag(&mut args, "--json");
    let with_rules = take_flag(&mut args, "--rules");
    no_unknown_opts(&args)?;
    if args.is_empty() {
        return Err("parse needs at least one element string".to_string());
    }
    let mut results = Vec::new();
    for (i, input) in args.iter().enumerate() {
        results.push(report::check_input(i + 1, input, ref_year, with_rules));
    }
    if as_json {
        print_json_array(&results, ref_year);
    } else {
        for r in &results {
            print_result(r, ref_year);
        }
    }
    Ok(exit_code(&results))
}

fn cmd_build(args: &[String], ref_year: u32) -> Result<u8, String> {
    let pairs = parse_pairs(args)?;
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

fn cmd_validate(mut args: Vec<String>) -> Result<u8, String> {
    let ref_year = ref_year_opt(&mut args)?;
    let as_json = take_flag(&mut args, "--json");
    let as_csv = take_flag(&mut args, "--csv");
    let no_rules = take_flag(&mut args, "--no-rules");
    no_unknown_opts(&args)?;
    if as_json && as_csv {
        return Err("--json and --csv cannot be used together".to_string());
    }
    if args.len() != 1 {
        return Err("validate needs exactly one file".to_string());
    }
    let path = &args[0];
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read '{}': {}", path, e))?;
    let results = report::check_text(&text, ref_year, !no_rules);
    if results.is_empty() {
        return Err(format!("'{}' has no data lines", path));
    }
    if as_json {
        println!("{}", report::batch_json(path, &results, ref_year));
    } else if as_csv {
        print!("{}", report::batch_csv(&results));
    } else {
        print!("{}", report::batch_text(&results));
    }
    Ok(exit_code(&results))
}

fn cmd_dl(mut args: Vec<String>) -> Result<u8, String> {
    if args.is_empty() {
        return Err("dl needs 'parse' or 'build'".to_string());
    }
    let sub = args.remove(0);
    let ref_year = ref_year_opt(&mut args)?;
    match sub.as_str() {
        "parse" => {
            let as_json = take_flag(&mut args, "--json");
            no_unknown_opts(&args)?;
            if args.is_empty() {
                return Err("dl parse needs at least one URI".to_string());
            }
            let mut results = Vec::new();
            for (i, uri) in args.iter().enumerate() {
                results.push(report::from_parsed(i + 1, uri, dl::parse(uri, ref_year), false));
            }
            if as_json {
                print_json_array(&results, ref_year);
            } else {
                for r in &results {
                    print_result(r, ref_year);
                    if r.is_valid() {
                        println!("  HRI: {}", hri_of(&r.elements));
                    }
                }
            }
            Ok(exit_code(&results))
        }
        "build" => {
            let base = match take_opt(&mut args, "--base")? {
                Some(b) => b,
                None => dl::DEFAULT_BASE.to_string(),
            };
            no_unknown_opts(&args)?;
            let mut pairs = parse_pairs(&args)?;
            // Values accept the same escapes as the bracket form: \( \) \\.
            for pair in pairs.iter_mut() {
                match element::unescape_value(&pair.1) {
                    Ok(v) => pair.1 = v,
                    Err(e) => {
                        println!("INVALID  {}", e);
                        return Ok(1);
                    }
                }
            }
            match dl::build(&pairs, &base, ref_year) {
                Ok(uri) => {
                    println!("{}", uri);
                    Ok(0)
                }
                Err(e) => {
                    println!("INVALID  {}", e);
                    Ok(1)
                }
            }
        }
        other => Err(format!("unknown dl command '{}'; use 'parse' or 'build'", other)),
    }
}

fn cmd_barcode(mut args: Vec<String>) -> Result<u8, String> {
    let ref_year = ref_year_opt(&mut args)?;
    let out_path = take_opt(&mut args, "--out")?;
    no_unknown_opts(&args)?;
    let pairs = parse_pairs(&args)?;
    let built = match element::build(&pairs, ref_year) {
        Ok(b) => b,
        Err(e) => {
            println!("INVALID  {}", e);
            return Ok(1);
        }
    };
    let values = match code128::encode(&built.raw) {
        Ok(v) => v,
        Err(e) => {
            println!("INVALID  {}", e);
            return Ok(1);
        }
    };
    let image = code128::svg(&values, &built.hri);
    match out_path {
        Some(p) => {
            std::fs::write(&p, &image).map_err(|e| format!("cannot write '{}': {}", p, e))?;
            println!("Wrote {} ({} symbols): {}", p, values.len(), built.hri);
        }
        None => print!("{}", image),
    }
    Ok(0)
}

fn cmd_decode_symbols(mut args: Vec<String>) -> Result<u8, String> {
    let ref_year = ref_year_opt(&mut args)?;
    no_unknown_opts(&args)?;
    // Accept one quoted list or separate arguments.
    let mut values: Vec<u8> = Vec::new();
    for arg in &args {
        for token in arg.split_whitespace() {
            match token.parse::<u8>() {
                Ok(v) => values.push(v),
                Err(_) => return Err(format!("'{}' is not a symbol value (0 to 106)", token)),
            }
        }
    }
    if values.is_empty() {
        return Err("decode-symbols needs symbol values, for example \"105 102 10 100 33 34 5 106\"".to_string());
    }
    let raw = match code128::decode(&values) {
        Ok(r) => r,
        Err(e) => {
            println!("INVALID  {}", e);
            return Ok(1);
        }
    };
    let result = report::check_input(1, &raw, ref_year, false);
    if result.is_valid() {
        println!("HRI:  {}", hri_of(&result.elements));
    }
    print_result(&result, ref_year);
    Ok(exit_code(&[result]))
}

fn cmd_convert(mut args: Vec<String>) -> Result<u8, String> {
    let to = match take_opt(&mut args, "--to")? {
        Some(t) => t,
        None => return Err("convert needs --to hri, raw or dl".to_string()),
    };
    let base = take_opt(&mut args, "--base")?;
    let ref_year = ref_year_opt(&mut args)?;
    no_unknown_opts(&args)?;
    if to != "hri" && to != "raw" && to != "dl" {
        return Err(format!("--to must be hri, raw or dl, found '{}'", to));
    }
    if base.is_some() && to != "dl" {
        return Err("--base works only with --to dl".to_string());
    }
    let base = match base {
        Some(b) => b,
        None => dl::DEFAULT_BASE.to_string(),
    };
    if args.is_empty() {
        return Err("convert needs at least one input".to_string());
    }
    let mut bad = false;
    for input in &args {
        match convert_one(input, &to, &base, ref_year) {
            Ok(text) => println!("{}", text),
            Err(e) => {
                println!("INVALID  {}", e);
                bad = true;
            }
        }
    }
    Ok(if bad { 1 } else { 0 })
}

/// Parse one input in any form (HRI, raw or Digital Link URI) and render it in the form `to`.
fn convert_one(input: &str, to: &str, base: &str, ref_year: u32) -> Result<String, String> {
    let trimmed = input.trim();
    let elements = if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        dl::parse(trimmed, ref_year)?
    } else {
        element::parse(trimmed, ref_year)?
    };
    let mut pairs: Vec<(String, String)> = Vec::new();
    for e in &elements {
        pairs.push((e.def.code.to_string(), e.value.clone()));
    }
    if to == "hri" {
        Ok(hri_of(&elements))
    } else if to == "raw" {
        let built = element::build(&pairs, ref_year)?;
        Ok(built.raw_display())
    } else {
        dl::build(&pairs, base, ref_year)
    }
}

/// Human-readable form of a list of elements.
fn hri_of(elements: &[element::Element]) -> String {
    let mut s = String::new();
    for e in elements {
        s.push_str(&format!("({}){}", e.def.code, e.value));
    }
    s
}

/// Print one result: the input, then each element, error or broken rule.
fn print_result(r: &report::LineResult, ref_year: u32) {
    println!("Input: {}", element::show_gs(&r.input));
    if let Some(e) = &r.error {
        println!("  ERROR: {}", e);
    }
    for e in &r.elements {
        println!("  {}", element::describe(e, ref_year));
    }
    for e in &r.rule_errors {
        println!("  RULE: {}", e);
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
        print_result(&report::check_input(0, line, DEMO_REF_YEAR, false), DEMO_REF_YEAR);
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

    println!();
    println!("-- Association rules (parse --rules) --");
    for input in [
        "(00)002000000000000011(02)12000000000012(37)24(3301)012345",
        "(01)12000000000012(37)24",
    ] {
        print_result(&report::check_input(0, input, DEMO_REF_YEAR, true), DEMO_REF_YEAR);
    }

    println!();
    println!("-- GS1 Digital Link (same data) --");
    let uri = dl::build(&pairs, dl::DEFAULT_BASE, DEMO_REF_YEAR)?;
    println!("URI:  {}", uri);
    let back = dl::parse(&uri, DEMO_REF_YEAR)?;
    println!("Back: {}", hri_of(&back));

    println!();
    println!("-- GS1-128 barcode (Code 128 symbol values, same data) --");
    let values = code128::encode(&b.raw)?;
    let text: Vec<String> = values.iter().map(|v| v.to_string()).collect();
    println!("Symbols: {}", text.join(" "));
    println!("Modules: {}", code128::widths(&values).bytes().map(|c| (c - b'0') as u32).sum::<u32>());

    println!();
    println!("-- Batch validation (samples/batch.txt) --");
    print!("{}", report::batch_text(&report::check_text(BATCH_SAMPLE, DEMO_REF_YEAR, true)));
    Ok(0)
}
