//! GS1-128 element strings: parse, validate, build and describe.
//!
//! Two input forms are accepted:
//! - Raw: the data as a scanner sends it. FNC1 separators are the ASCII GS
//!   character (0x1D). A leading symbology identifier such as "]C1" is removed.
//! - Human-readable (HRI): AIs in brackets, for example "(01)12000000000012(10)LOT-A".

use crate::ai::{self, AiDef, Kind};
use crate::check_digit;
use crate::date;
use crate::error::Gs1Error;

/// The FNC1 separator in transmitted data (ASCII group separator).
pub const GS: char = '\u{1d}';

/// Symbology identifiers that a scanner can put in front of GS1 data.
const SYMBOLOGY_IDS: &[&str] = &["]C1", "]e0", "]d2", "]Q3", "]J1"];

/// One AI and its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub def: &'static AiDef,
    pub value: String,
}

/// The output of `build`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    /// Raw data with GS characters where FNC1 is needed.
    pub raw: String,
    /// Human-readable form, for example "(01)12000000000012(10)LOT-A".
    pub hri: String,
}

impl Built {
    /// Raw data with each GS shown as "<GS>", safe to print.
    pub fn raw_display(&self) -> String {
        show_gs(&self.raw)
    }
}

/// Replace each GS character with the text "<GS>".
pub fn show_gs(s: &str) -> String {
    s.replace(GS, "<GS>")
}

/// Check one value against the rules of its AI.
pub fn validate_value(def: &AiDef, value: &str, ref_year: u32) -> Result<(), String> {
    let n = value.chars().count();
    if n < def.min_len || n > def.max_len {
        let rule = if def.min_len == def.max_len {
            format!("exactly {}", def.max_len)
        } else {
            format!("{} to {}", def.min_len, def.max_len)
        };
        return Err(format!(
            "AI ({}) {}: value '{}' has {} characters; it must have {}",
            def.code,
            def.title,
            show_gs(value),
            n,
            rule
        ));
    }
    match def.kind {
        Kind::Sscc | Kind::Gtin | Kind::Gln => {
            if !check_digit::all_digits(value) {
                return Err(format!("AI ({}) {}: '{}' must be digits", def.code, def.title, value));
            }
            if !check_digit::verify(value)? {
                let expected = check_digit::compute(&value[..value.len() - 1])?;
                return Err(format!(
                    "AI ({}) {}: '{}' has a wrong check digit; expected {}",
                    def.code, def.title, value, expected
                ));
            }
        }
        Kind::Date => {
            if let Err(e) = date::parse_yymmdd(value, ref_year) {
                return Err(format!("AI ({}) {}: {}", def.code, def.title, e));
            }
        }
        Kind::DateTime => {
            if let Err(e) = date::parse_yymmddhhmm(value, ref_year) {
                return Err(format!("AI ({}) {}: {}", def.code, def.title, e));
            }
        }
        Kind::Count | Kind::WeightKg(_) | Kind::WeightLb(_) | Kind::Digits => {
            if !check_digit::all_digits(value) {
                return Err(format!("AI ({}) {}: '{}' must be digits", def.code, def.title, value));
            }
        }
        Kind::Text => {
            for c in value.chars() {
                if !ai::is_cset82(c) {
                    return Err(format!(
                        "AI ({}) {}: character {:?} is not in GS1 character set 82",
                        def.code, def.title, c
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Parse raw data (FNC1 = GS character).
pub fn parse_raw(input: &str, ref_year: u32) -> Result<Vec<Element>, String> {
    let mut s = input;
    for id in SYMBOLOGY_IDS {
        if let Some(rest) = s.strip_prefix(*id) {
            s = rest;
            break;
        }
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out: Vec<Element> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == GS {
            // A leading FNC1 or an FNC1 after a predefined-length AI is allowed.
            i += 1;
            continue;
        }
        let rest: String = chars[i..].iter().collect();
        let def = match ai::match_prefix(&rest) {
            Some(d) => d,
            None => {
                let head: String = chars[i..].iter().take(4).collect();
                return Err(format!(
                    "unknown or unsupported AI at position {}: '{}'",
                    i,
                    show_gs(&head)
                ));
            }
        };
        i += def.code.len();
        let value: String;
        if def.predefined {
            if i + def.max_len > chars.len() {
                let got: String = chars[i..].iter().collect();
                return Err(format!(
                    "AI ({}) {}: needs {} characters, found '{}'",
                    def.code,
                    def.title,
                    def.max_len,
                    show_gs(&got)
                ));
            }
            value = chars[i..i + def.max_len].iter().collect();
            i += def.max_len;
        } else {
            let mut j = i;
            while j < chars.len() && chars[j] != GS {
                j += 1;
            }
            value = chars[i..j].iter().collect();
            i = j;
        }
        validate_value(def, &value, ref_year)?;
        out.push(Element { def, value });
    }
    if out.is_empty() {
        return Err("no GS1 data found".to_string());
    }
    Ok(out)
}

/// Read a value from `chars[start..]` and resolve the escapes `\(`, `\)` and `\\`.
/// When `stop_at_paren` is true, an unescaped '(' ends the value.
/// Return the value and the index after it. Error positions count from 0 in `chars`.
fn read_value(chars: &[char], start: usize, stop_at_paren: bool) -> Result<(String, usize), String> {
    let mut value = String::new();
    let mut i = start;
    while i < chars.len() {
        let c = chars[i];
        if c == '(' && stop_at_paren {
            break;
        }
        if c == '\\' {
            if i + 1 < chars.len() && (chars[i + 1] == '(' || chars[i + 1] == ')' || chars[i + 1] == '\\') {
                value.push(chars[i + 1]);
                i += 2;
                continue;
            }
            return Err(format!(
                "bad escape at position {}: a backslash must come before '(', ')' or '\\'",
                i
            ));
        }
        value.push(c);
        i += 1;
    }
    Ok((value, i))
}

/// Resolve the escapes `\(`, `\)` and `\\` in one value, for example a `dl build` value.
pub fn unescape_value(s: &str) -> Result<String, String> {
    let chars: Vec<char> = s.chars().collect();
    let (value, _) = read_value(&chars, 0, false)?;
    Ok(value)
}

/// Parse the human-readable form "(AI)value(AI)value...".
///
/// In a value, `\(` and `\)` are literal parentheses and `\\` is a backslash.
pub fn parse_hri(input: &str, ref_year: u32) -> Result<Vec<Element>, String> {
    let chars: Vec<char> = input.trim().chars().collect();
    let mut out: Vec<Element> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '(' {
            let rest: String = chars[i..].iter().collect();
            return Err(format!("expected '(' before an AI, found '{}'", rest));
        }
        let mut close = i + 1;
        while close < chars.len() && chars[close] != ')' {
            close += 1;
        }
        if close >= chars.len() {
            let rest: String = chars[i..].iter().collect();
            return Err(format!("missing ')' in '{}'", rest));
        }
        let code: String = chars[i + 1..close].iter().collect();
        let def = match ai::lookup(&code) {
            Some(d) => d,
            None => return Err(format!("unknown or unsupported AI ({})", code)),
        };
        let (value, end) = read_value(&chars, close + 1, true)?;
        validate_value(def, &value, ref_year)?;
        out.push(Element { def, value });
        i = end;
    }
    if out.is_empty() {
        return Err("no GS1 data found".to_string());
    }
    Ok(out)
}

/// Parse either form. The text "<GS>" is read as the GS character.
pub fn parse(input: &str, ref_year: u32) -> Result<Vec<Element>, String> {
    let cleaned = input.trim().replace("<GS>", "\u{1d}");
    if cleaned.starts_with('(') {
        parse_hri(&cleaned, ref_year)
    } else {
        parse_raw(&cleaned, ref_year)
    }
}

/// Same as `parse`, but the error tells the kind of problem.
/// The message text is the same as the `String` error of `parse`.
pub fn parse_typed(input: &str, ref_year: u32) -> Result<Vec<Element>, Gs1Error> {
    match parse(input, ref_year) {
        Ok(v) => Ok(v),
        Err(msg) => Err(classify(msg)),
    }
}

/// Sort a `parse` error message into a `Gs1Error` variant by its fixed wording.
fn classify(msg: String) -> Gs1Error {
    // The last clause of a message names the rule that failed.
    let last: String = match msg.rfind("; ") {
        Some(p) => msg[p + 2..].to_string(),
        None => String::new(),
    };
    let starts_with_ai = msg.starts_with("AI (");
    let is_check = starts_with_ai && msg.contains(" has a wrong check digit; ") && last.starts_with("expected ");
    let is_length = starts_with_ai && (last.starts_with("it must have ") || msg.contains(": needs "));
    if is_check {
        Gs1Error::Check(msg)
    } else if is_length {
        Gs1Error::Length(msg)
    } else {
        Gs1Error::Syntax(msg)
    }
}

/// Build an element string from (AI, value) pairs. The order is kept.
/// FNC1 (GS) goes after each variable-length value that is not last.
pub fn build(pairs: &[(String, String)], ref_year: u32) -> Result<Built, String> {
    if pairs.is_empty() {
        return Err("give at least one AI=value pair".to_string());
    }
    let mut raw = String::new();
    let mut hri = String::new();
    for (idx, pair) in pairs.iter().enumerate() {
        let code = pair.0.as_str();
        let value = pair.1.as_str();
        let def = match ai::lookup(code) {
            Some(d) => d,
            None => return Err(format!("unknown or unsupported AI ({})", code)),
        };
        validate_value(def, value, ref_year)?;
        raw.push_str(def.code);
        raw.push_str(value);
        if !def.predefined && idx + 1 < pairs.len() {
            raw.push(GS);
        }
        hri.push('(');
        hri.push_str(def.code);
        hri.push(')');
        hri.push_str(value);
    }
    Ok(Built { raw, hri })
}

/// Format a six-digit weight with `decimals` implied decimal places.
pub fn format_weight(value: &str, decimals: u32) -> String {
    let d = decimals as usize;
    let split = if d > value.len() { 0 } else { value.len() - d };
    let int_part = value[..split].trim_start_matches('0');
    let int_part = if int_part.is_empty() { "0" } else { int_part };
    if d == 0 {
        int_part.to_string()
    } else {
        format!("{}.{}", int_part, &value[split..])
    }
}

/// One human-readable line for an element, for example
/// "(17) USE BY OR EXPIRY: 261231 -> 2026-12-31".
pub fn describe(e: &Element, ref_year: u32) -> String {
    let head = format!("({}) {}: {}", e.def.code, e.def.title, e.value);
    match e.def.kind {
        Kind::Date => match date::parse_yymmdd(&e.value, ref_year) {
            Ok(d) => format!("{} -> {}", head, d),
            Err(_) => head,
        },
        Kind::WeightKg(dec) => format!("{} -> {} kg", head, format_weight(&e.value, dec)),
        Kind::WeightLb(dec) => format!("{} -> {} lb", head, format_weight(&e.value, dec)),
        Kind::Gln => format!("{} -> GLN, check digit {} OK", head, &e.value[12..13]),
        Kind::Digits => head,
        Kind::Count => {
            let n = e.value.trim_start_matches('0');
            let n = if n.is_empty() { "0" } else { n };
            format!("{} -> {} units", head, n)
        }
        Kind::Sscc => format!(
            "{} -> extension {}, check digit {} OK",
            head,
            &e.value[0..1],
            &e.value[17..18]
        ),
        Kind::Gtin => format!(
            "{} -> indicator {}, check digit {} OK",
            head,
            &e.value[0..1],
            &e.value[13..14]
        ),
        Kind::Text => head,
        Kind::DateTime => match date::parse_yymmddhhmm(&e.value, ref_year) {
            Ok((d, hour, minute)) => format!("{} -> {} {:02}:{:02}", head, d, hour, minute),
            Err(_) => head,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const Y: u32 = 2026;

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|p| (p.0.to_string(), p.1.to_string()))
            .collect()
    }

    fn codes(v: &[Element]) -> Vec<&'static str> {
        v.iter().map(|e| e.def.code).collect()
    }

    #[test]
    fn parses_hri() {
        let v = parse_hri("(01)12000000000012(17)261231(10)LOT-A1", Y).unwrap();
        assert_eq!(codes(&v), vec!["01", "17", "10"]);
        assert_eq!(v[2].value, "LOT-A1");
    }

    #[test]
    fn parses_raw_with_fnc1() {
        let raw = "]C10112000000000012\u{1d}10LOT-A1\u{1d}21SN0001";
        // The GS after a predefined AI is tolerated.
        let v = parse_raw(raw, Y).unwrap();
        assert_eq!(codes(&v), vec!["01", "10", "21"]);
        assert_eq!(v[1].value, "LOT-A1");
        assert_eq!(v[2].value, "SN0001");
    }

    #[test]
    fn predefined_ai_needs_no_fnc1() {
        let v = parse_raw("011200000000001217261231310200125010LOT-7", Y).unwrap();
        assert_eq!(codes(&v), vec!["01", "17", "3102", "10"]);
        assert_eq!(v[2].value, "001250");
        assert_eq!(v[3].value, "LOT-7");
    }

    #[test]
    fn parse_accepts_gs_text() {
        let v = parse("00002000000000000011<GS>", Y).unwrap();
        assert_eq!(v.len(), 1);
        let v = parse("10ABC<GS>3724", Y).unwrap();
        assert_eq!(codes(&v), vec!["10", "37"]);
        assert_eq!(v[1].value, "24");
    }

    #[test]
    fn missing_fnc1_makes_lot_too_long() {
        // Without GS the lot runs to the end and is longer than 20 characters.
        let err = parse_raw("10LOT-0000000000000001721123137", Y).unwrap_err();
        assert!(err.contains("BATCH/LOT"), "{}", err);
    }

    #[test]
    fn rejects_bad_check_digit() {
        let err = parse("(01)12000000000013", Y).unwrap_err();
        assert!(err.contains("expected 2"), "{}", err);
    }

    #[test]
    fn rejects_bad_dates() {
        assert!(parse("(17)261301", Y).is_err());
        assert!(parse("(11)250229", Y).is_err());
        assert!(parse("(15)270600", Y).is_ok());
    }

    #[test]
    fn rejects_bad_text_and_unknown_ai() {
        assert!(parse("(10)LOT A", Y).is_err());
        assert!(parse("(99)ABC", Y).is_err());
        assert!(parse("9912345", Y).is_err());
        assert!(parse("", Y).is_err());
        assert!(parse("(10)", Y).is_err());
        assert!(parse("(37)12AB", Y).is_err());
        assert!(parse("(01)1200", Y).is_err());
        assert!(parse("01120000", Y).is_err());
    }

    #[test]
    fn builds_with_fnc1_only_where_needed() {
        let b = build(
            &pairs(&[("01", "12000000000012"), ("10", "LOT-A1"), ("17", "261231"), ("21", "SN0001")]),
            Y,
        )
        .unwrap();
        assert_eq!(b.raw, "011200000000001210LOT-A1\u{1d}1726123121SN0001");
        assert_eq!(b.raw_display(), "011200000000001210LOT-A1<GS>1726123121SN0001");
        assert_eq!(b.hri, "(01)12000000000012(10)LOT-A1(17)261231(21)SN0001");
    }

    #[test]
    fn build_then_parse_round_trip() {
        let input = pairs(&[
            ("00", "002000000000000011"),
            ("37", "24"),
            ("3103", "012345"),
            ("10", "B-99"),
        ]);
        let b = build(&input, Y).unwrap();
        let v = parse_raw(&b.raw, Y).unwrap();
        let back: Vec<(String, String)> = v
            .iter()
            .map(|e| (e.def.code.to_string(), e.value.clone()))
            .collect();
        assert_eq!(back, input);
        let h = parse_hri(&b.hri, Y).unwrap();
        assert_eq!(h, v);
    }

    #[test]
    fn build_rejects_bad_input() {
        assert!(build(&[], Y).is_err());
        assert!(build(&pairs(&[("01", "12000000000013")]), Y).is_err());
        assert!(build(&pairs(&[("42", "X")]), Y).is_err());
    }

    #[test]
    fn weight_format() {
        assert_eq!(format_weight("001250", 2), "12.50");
        assert_eq!(format_weight("001250", 0), "1250");
        assert_eq!(format_weight("000005", 5), "0.00005");
        assert_eq!(format_weight("012345", 3), "12.345");
        assert_eq!(format_weight("000000", 1), "0.0");
    }

    #[test]
    fn describe_lines() {
        let v = parse("(00)002000000000000011(01)12000000000012(17)270600(3102)001250(37)0024(10)LOT-A1", Y)
            .unwrap();
        let lines: Vec<String> = v.iter().map(|e| describe(e, Y)).collect();
        assert_eq!(lines[0], "(00) SSCC: 002000000000000011 -> extension 0, check digit 1 OK");
        assert_eq!(lines[1], "(01) GTIN: 12000000000012 -> indicator 1, check digit 2 OK");
        assert_eq!(
            lines[2],
            "(17) USE BY OR EXPIRY: 270600 -> 2027-06 (day not given, last day 30)"
        );
        assert_eq!(lines[3], "(3102) NET WEIGHT (kg): 001250 -> 12.50 kg");
        assert_eq!(lines[4], "(37) COUNT: 0024 -> 24 units");
        assert_eq!(lines[5], "(10) BATCH/LOT: LOT-A1");
    }

    #[test]
    fn parses_new_ais_in_raw_form() {
        // 02, 13, 20, 410 and 3202 are predefined; 240, 400 and 420 need FNC1.
        let raw = "021200000000001213261015200141002000000000113202000500\
                   240ADD-1\u{1d}400PO-77\u{1d}42090210";
        let v = parse_raw(raw, Y).unwrap();
        assert_eq!(codes(&v), vec!["02", "13", "20", "410", "3202", "240", "400", "420"]);
        assert_eq!(v[2].value, "01");
        assert_eq!(v[3].value, "0200000000011");
        assert_eq!(v[7].value, "90210");
    }

    #[test]
    fn gln_check_digit_is_checked() {
        // Vectors were cross-checked with an independent script.
        for code in ["410", "411", "412", "413", "414"] {
            assert!(parse(&format!("({}){}", code, "0200000000011"), Y).is_ok(), "{}", code);
            let err = parse(&format!("({}){}", code, "0200000000012"), Y).unwrap_err();
            assert!(err.contains("expected 1"), "{}", err);
        }
        assert!(parse("(414)020000000001", Y).is_err());
        assert!(parse("(414)020000000001A", Y).is_err());
    }

    #[test]
    fn checks_new_ai_values() {
        assert!(parse("(02)12000000000013", Y).is_err());
        assert!(parse("(13)261301", Y).is_err());
        assert!(parse("(20)1", Y).is_err());
        assert!(parse("(20)AB", Y).is_err());
        assert!(parse("(240)A B", Y).is_err());
        assert!(parse(&format!("(241){}", "P".repeat(31)), Y).is_err());
        assert!(parse(&format!("(241){}", "P".repeat(30)), Y).is_ok());
        assert!(parse(&format!("(400){}", "P".repeat(31)), Y).is_err());
        assert!(parse(&format!("(420){}", "1".repeat(21)), Y).is_err());
        assert!(parse(&format!("(420){}", "1".repeat(20)), Y).is_ok());
        assert!(parse("(3300)12345A", Y).is_err());
    }

    #[test]
    fn describe_new_kinds() {
        let v = parse(
            "(02)12000000000012(13)261015(20)01(414)0200000000011(3202)000500(3301)012345(241)CP-9",
            Y,
        )
        .unwrap();
        let lines: Vec<String> = v.iter().map(|e| describe(e, Y)).collect();
        assert_eq!(lines[0], "(02) CONTENT: 12000000000012 -> indicator 1, check digit 2 OK");
        assert_eq!(lines[1], "(13) PACK DATE: 261015 -> 2026-10-15");
        assert_eq!(lines[2], "(20) VARIANT: 01");
        assert_eq!(lines[3], "(414) LOC No.: 0200000000011 -> GLN, check digit 1 OK");
        assert_eq!(lines[4], "(3202) NET WEIGHT (lb): 000500 -> 5.00 lb");
        assert_eq!(lines[5], "(3301) GROSS WEIGHT (kg): 012345 -> 1234.5 kg");
        assert_eq!(lines[6], "(241) CUST. PART No.: CP-9");
    }

    #[test]
    fn build_places_fnc1_after_new_variable_ais() {
        let b = build(
            &pairs(&[("400", "PO-77"), ("410", "0200000000011"), ("420", "90210"), ("20", "01")]),
            Y,
        )
        .unwrap();
        assert_eq!(b.raw, "400PO-77\u{1d}410020000000001142090210\u{1d}2001");
        assert_eq!(b.hri, "(400)PO-77(410)0200000000011(420)90210(20)01");
    }

    // ---- Round 1: new AIs ----

    #[test]
    fn element_ai_30_good_and_bad() {
        let v = parse("(30)00000024", Y).unwrap();
        assert_eq!(describe(&v[0], Y), "(30) VAR. COUNT: 00000024 -> 24 units");
        assert!(parse("(30)5", Y).is_ok());
        let err = parse("(30)123456789", Y).unwrap_err();
        assert!(err.contains("has 9 characters; it must have 1 to 8"), "{}", err);
        let err = parse("(30)12A", Y).unwrap_err();
        assert!(err.contains("must be digits"), "{}", err);
        assert!(parse("(30)", Y).is_err());
    }

    #[test]
    fn element_ai_3400_to_3405_good_and_bad() {
        for code in ["3400", "3401", "3402", "3403", "3404", "3405"] {
            assert!(parse(&format!("({})012345", code), Y).is_ok(), "{}", code);
            let err = parse(&format!("({})12345", code), Y).unwrap_err();
            assert!(err.contains("it must have exactly 6"), "{}", err);
            let err = parse(&format!("({})12345A", code), Y).unwrap_err();
            assert!(err.contains("must be digits"), "{}", err);
        }
        let v = parse("(3400)000100(3405)012345", Y).unwrap();
        assert_eq!(describe(&v[0], Y), "(3400) GROSS WEIGHT (lb): 000100 -> 100 lb");
        assert_eq!(describe(&v[1], Y), "(3405) GROSS WEIGHT (lb): 012345 -> 0.12345 lb");
    }

    #[test]
    fn element_ai_3402_decimals() {
        let v = parse("(3402)012345", Y).unwrap();
        assert_eq!(describe(&v[0], Y), "(3402) GROSS WEIGHT (lb): 012345 -> 123.45 lb");
        // 34nn is predefined length: no FNC1 is needed after it in raw data.
        let v = parse_raw("0112000000000012340201234510LOT-1", Y).unwrap();
        assert_eq!(codes(&v), vec!["01", "3402", "10"]);
        assert_eq!(v[1].value, "012345");
    }

    #[test]
    fn element_ai_91_to_98_length() {
        for code in ["91", "92", "93", "94", "95", "96", "97", "98"] {
            let ok = format!("({}){}", code, "A".repeat(90));
            assert!(parse(&ok, Y).is_ok(), "{}", code);
            let long = format!("({}){}", code, "A".repeat(91));
            let err = parse(&long, Y).unwrap_err();
            assert!(err.contains("has 91 characters; it must have 1 to 90"), "{}", err);
            let err = parse(&format!("({})A B", code), Y).unwrap_err();
            assert!(err.contains("not in GS1 character set 82"), "{}", err);
        }
        assert_eq!(describe(&parse("(91)DEMO-INT-1", Y).unwrap()[0], Y), "(91) INTERNAL: DEMO-INT-1");
        // AI 99 stays unsupported.
        assert!(parse("(99)ABC", Y).is_err());
    }

    #[test]
    fn element_ai_7003_good_and_bad() {
        let v = parse("(7003)2611301430", Y).unwrap();
        assert_eq!(describe(&v[0], Y), "(7003) EXPIRY TIME: 2611301430 -> 2026-11-30 14:30");
        assert!(parse("(7003)2612312359", Y).is_ok());
        assert!(parse("(7003)2601010000", Y).is_ok());
        let err = parse("(7003)261130143", Y).unwrap_err();
        assert!(err.contains("it must have exactly 10"), "{}", err);
        assert!(parse("(7003)26113014300", Y).is_err());
        let err = parse("(7003)26113014AB", Y).unwrap_err();
        assert!(err.contains("must be 10 digits (YYMMDDhhmm)"), "{}", err);
        let err = parse("(7003)2613011430", Y).unwrap_err();
        assert!(err.contains("month 13"), "{}", err);
        let err = parse("(7003)2611001430", Y).unwrap_err();
        assert!(err.contains("day 00"), "{}", err);
        assert!(parse("(7003)2502291200", Y).is_err());
    }

    #[test]
    fn element_ai_7003_hour_24_fails() {
        let err = parse("(7003)2611302400", Y).unwrap_err();
        assert_eq!(err, "AI (7003) EXPIRY TIME: time '2400' has hour 24; use 00-23");
        assert!(parse("(7003)2611302300", Y).is_ok());
    }

    #[test]
    fn element_ai_7003_minute_60_fails() {
        let err = parse("(7003)2611301460", Y).unwrap_err();
        assert_eq!(err, "AI (7003) EXPIRY TIME: time '1460' has minute 60; use 00-59");
        assert!(parse("(7003)2611301459", Y).is_ok());
    }

    #[test]
    fn element_fnc1_after_7003() {
        let b = build(&pairs(&[("01", "12000000000012"), ("7003", "2611301430"), ("10", "LOT-1")]), Y).unwrap();
        assert_eq!(b.raw, "011200000000001270032611301430\u{1d}10LOT-1");
        // Last AI: no FNC1.
        let b = build(&pairs(&[("01", "12000000000012"), ("7003", "2611301430")]), Y).unwrap();
        assert_eq!(b.raw, "011200000000001270032611301430");
        // Without the FNC1 the value of 7003 runs on and is too long.
        let err = parse_raw("01120000000000127003261130143010LOT-1", Y).unwrap_err();
        assert!(err.contains("EXPIRY TIME"), "{}", err);
    }

    #[test]
    fn element_round1_build_round_trip() {
        let input = pairs(&[
            ("30", "24"),
            ("3400", "000100"),
            ("3401", "000101"),
            ("3402", "000102"),
            ("3403", "000103"),
            ("3404", "000104"),
            ("3405", "012345"),
            ("91", "DEMO-INT-91"),
            ("98", "Z"),
            ("7003", "2611301430"),
            ("01", "12000000000012"),
        ]);
        let b = build(&input, Y).unwrap();
        assert_eq!(
            b.raw,
            "3024\u{1d}340000010034010001013402000102340300010334040001043405012345\
             91DEMO-INT-91\u{1d}98Z\u{1d}70032611301430\u{1d}0112000000000012"
        );
        let v = parse_raw(&b.raw, Y).unwrap();
        let back: Vec<(String, String)> = v
            .iter()
            .map(|e| (e.def.code.to_string(), e.value.clone()))
            .collect();
        assert_eq!(back, input);
        assert_eq!(parse_hri(&b.hri, Y).unwrap(), v);
    }

    // ---- Round 1: escapes in the human-readable form ----

    #[test]
    fn element_hri_escaped_paren_in_lot() {
        let v = parse("(01)12000000000012(10)LOT\\(1\\)(21)SN-1", Y).unwrap();
        assert_eq!(codes(&v), vec!["01", "10", "21"]);
        assert_eq!(v[1].value, "LOT(1)");
        assert_eq!(v[2].value, "SN-1");
        // Output stays unescaped.
        assert_eq!(describe(&v[1], Y), "(10) BATCH/LOT: LOT(1)");
    }

    #[test]
    fn element_hri_escaped_backslash() {
        assert_eq!(unescape_value("A\\\\B").unwrap(), "A\\B");
        assert_eq!(unescape_value("X\\(\\)\\\\").unwrap(), "X()\\");
        // The escape is read, but a backslash is not in character set 82.
        let err = parse("(10)A\\\\B", Y).unwrap_err();
        assert!(err.contains("not in GS1 character set 82"), "{}", err);
        assert!(!err.contains("bad escape"), "{}", err);
    }

    #[test]
    fn element_hri_bad_escape_errors() {
        let msg = "bad escape at position 6: a backslash must come before '(', ')' or '\\'";
        assert_eq!(parse_hri("(10)AB\\x", Y).unwrap_err(), msg);
        assert_eq!(parse_hri("(10)AB\\", Y).unwrap_err(), msg);
        assert_eq!(
            unescape_value("A\\n").unwrap_err(),
            "bad escape at position 1: a backslash must come before '(', ')' or '\\'"
        );
    }

    #[test]
    fn element_hri_unescaped_behavior_unchanged() {
        let v = parse_hri("(10)A)B(21)S", Y).unwrap();
        assert_eq!(v[0].value, "A)B");
        assert_eq!(parse_hri("10ABC", Y).unwrap_err(), "expected '(' before an AI, found '10ABC'");
        assert_eq!(parse_hri("(10ABC", Y).unwrap_err(), "missing ')' in '(10ABC'");
        assert_eq!(parse_hri("(42)X", Y).unwrap_err(), "unknown or unsupported AI (42)");
        assert_eq!(
            parse_hri("(01)12000000000012 (10)A", Y).unwrap_err(),
            "AI (01) GTIN: value '12000000000012 ' has 15 characters; it must have exactly 14"
        );
        assert_eq!(unescape_value("LOT-1").unwrap(), "LOT-1");
    }

    // ---- Round 2: AI 22 and AI 254 ----

    #[test]
    fn element_ai_22_good_and_bad() {
        let v = parse("(01)12000000000012(22)DEMO-CPV-1", Y).unwrap();
        assert_eq!(describe(&v[1], Y), "(22) CPV: DEMO-CPV-1");
        assert!(parse(&format!("(22){}", "C".repeat(20)), Y).is_ok());
        let err = parse(&format!("(22){}", "C".repeat(21)), Y).unwrap_err();
        assert!(err.contains("has 21 characters; it must have 1 to 20"), "{}", err);
        let err = parse("(22)CPV 1", Y).unwrap_err();
        assert!(err.contains("not in GS1 character set 82"), "{}", err);
        // Variable length: FNC1 after 22 when it is not last.
        let b = build(&pairs(&[("22", "CPV-1"), ("10", "L1")]), Y).unwrap();
        assert_eq!(b.raw, "22CPV-1\u{1d}10L1");
        assert_eq!(codes(&parse_raw(&b.raw, Y).unwrap()), vec!["22", "10"]);
    }

    #[test]
    fn element_ai_254_good_and_bad() {
        let v = parse("(414)0200000000011(254)DEMO-EXT-1", Y).unwrap();
        assert_eq!(describe(&v[1], Y), "(254) GLN EXTENSION COMPONENT: DEMO-EXT-1");
        assert!(parse(&format!("(254){}", "E".repeat(20)), Y).is_ok());
        let err = parse(&format!("(254){}", "E".repeat(21)), Y).unwrap_err();
        assert!(err.contains("has 21 characters; it must have 1 to 20"), "{}", err);
        let err = parse("(254)EXT#1", Y).unwrap_err();
        assert!(err.contains("not in GS1 character set 82"), "{}", err);
        let b = build(&pairs(&[("254", "EXT-1"), ("414", "0200000000011")]), Y).unwrap();
        assert_eq!(b.raw, "254EXT-1\u{1d}4140200000000011");
        assert_eq!(codes(&parse_raw(&b.raw, Y).unwrap()), vec!["254", "414"]);
    }
}
