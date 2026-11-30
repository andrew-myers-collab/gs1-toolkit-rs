//! GS1-128 element strings: parse, validate, build and describe.
//!
//! Two input forms are accepted:
//! - Raw: the data as a scanner sends it. FNC1 separators are the ASCII GS
//!   character (0x1D). A leading symbology identifier such as "]C1" is removed.
//! - Human-readable (HRI): AIs in brackets, for example "(01)12000000000012(10)LOT-A".

use crate::ai::{self, AiDef, Kind};
use crate::check_digit;
use crate::date;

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

/// Parse the human-readable form "(AI)value(AI)value...".
///
/// Limit: a value that contains "(" cannot be parsed in this form. Use raw data.
pub fn parse_hri(input: &str, ref_year: u32) -> Result<Vec<Element>, String> {
    let mut rest = input.trim();
    let mut out: Vec<Element> = Vec::new();
    while !rest.is_empty() {
        if !rest.starts_with('(') {
            return Err(format!("expected '(' before an AI, found '{}'", rest));
        }
        let close = match rest.find(')') {
            Some(p) => p,
            None => return Err(format!("missing ')' in '{}'", rest)),
        };
        let code = &rest[1..close];
        let def = match ai::lookup(code) {
            Some(d) => d,
            None => return Err(format!("unknown or unsupported AI ({})", code)),
        };
        rest = &rest[close + 1..];
        let end = match rest.find('(') {
            Some(p) => p,
            None => rest.len(),
        };
        let value = &rest[..end];
        validate_value(def, value, ref_year)?;
        out.push(Element {
            def,
            value: value.to_string(),
        });
        rest = &rest[end..];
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
}
