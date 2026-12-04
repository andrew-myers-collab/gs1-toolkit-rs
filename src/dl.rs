//! GS1 Digital Link URIs (uncompressed form): parse and build.
//!
//! Form: `https://<domain>[/<prefix>]/<primary AI>/<value>[/<qualifier AI>/<value>...][?<AI>=<value>&...]`
//!
//! - Primary keys: 01 (GTIN), 00 (SSCC), 414 (GLN).
//! - Path qualifiers: after 01, 22 then 10 then 21; after 414, 254.
//! - Other AIs go in the query string. Query keys that are not digits (for
//!   example `linkType`) are ignored.
//! - Values are percent-encoded. A GTIN-8/12/13 after 01 is padded to 14 digits.

use crate::ai;
use crate::element::{self, Element};

/// The base URI that `build` uses when none is given.
pub const DEFAULT_BASE: &str = "https://id.example.com";

const PRIMARY_KEYS: &[&str] = &["01", "00", "414"];

/// Path qualifiers allowed after a primary key, in the required order
/// (GS1 Digital Link: 01 then 22, 10, 21; 414 then 254).
fn qualifiers(primary: &str) -> &'static [&'static str] {
    if primary == "01" {
        &["22", "10", "21"]
    } else if primary == "414" {
        &["254"]
    } else {
        &[]
    }
}

/// Percent-encode a value. Only A-Z, a-z, 0-9, '-', '.' and '_' stay as they are.
pub fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b'_' {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn hex_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Decode "%XX" sequences. A '+' stays a '+'.
pub fn percent_decode(s: &str) -> Result<String, String> {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(format!("bad percent escape in '{}'", s));
            }
            let hi = hex_value(bytes[i + 1]);
            let lo = hex_value(bytes[i + 2]);
            match (hi, lo) {
                (Some(h), Some(l)) => out.push(h * 16 + l),
                _ => return Err(format!("bad percent escape in '{}'", s)),
            }
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| format!("'{}' does not decode to UTF-8 text", s))
}

/// Look up an AI, decode its value, and check it.
fn element_from(code: &str, raw_value: &str, ref_year: u32) -> Result<Element, String> {
    let def = match ai::lookup(code) {
        Some(d) => d,
        None => return Err(format!("unknown or unsupported AI ({})", code)),
    };
    let mut value = percent_decode(raw_value)?;
    if code == "01" {
        let n = value.len();
        if (n == 8 || n == 12 || n == 13) && value.bytes().all(|b| b.is_ascii_digit()) {
            value = format!("{:0>14}", value);
        }
    }
    element::validate_value(def, &value, ref_year)?;
    Ok(Element { def, value })
}

/// Parse a GS1 Digital Link URI into elements: path elements first, then query elements.
pub fn parse(uri: &str, ref_year: u32) -> Result<Vec<Element>, String> {
    let uri = uri.trim();
    let after_scheme = if let Some(r) = uri.strip_prefix("https://") {
        r
    } else if let Some(r) = uri.strip_prefix("http://") {
        r
    } else {
        return Err("a GS1 Digital Link URI must start with http:// or https://".to_string());
    };
    // Drop the fragment.
    let after_scheme = match after_scheme.find('#') {
        Some(p) => &after_scheme[..p],
        None => after_scheme,
    };
    let (before_query, query) = match after_scheme.find('?') {
        Some(p) => (&after_scheme[..p], &after_scheme[p + 1..]),
        None => (after_scheme, ""),
    };
    let path = match before_query.find('/') {
        Some(p) => &before_query[p..],
        None => return Err("the URI has no path".to_string()),
    };
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();

    // The primary key is the first key segment followed by an even number of segments.
    let mut start: Option<usize> = None;
    for (i, seg) in segments.iter().enumerate() {
        if PRIMARY_KEYS.iter().any(|k| *k == *seg) && (segments.len() - i) % 2 == 0 {
            start = Some(i);
            break;
        }
    }
    let start = match start {
        Some(s) => s,
        None => {
            return Err(
                "no GS1 primary key (01, 00 or 414) with a value found in the URI path".to_string(),
            )
        }
    };

    let mut out: Vec<Element> = Vec::new();
    let primary = segments[start];
    out.push(element_from(primary, segments[start + 1], ref_year)?);
    let allowed = qualifiers(primary);
    let mut next = 0;
    let mut i = start + 2;
    while i + 1 < segments.len() {
        let code = segments[i];
        let pos = match allowed.iter().position(|q| *q == code) {
            Some(p) if p >= next => p,
            _ => {
                return Err(format!(
                    "AI ({}) is not allowed in the path after AI ({}); allowed in order: {}",
                    code,
                    primary,
                    if allowed.is_empty() {
                        "none".to_string()
                    } else {
                        allowed.join(", ")
                    }
                ))
            }
        };
        next = pos + 1;
        out.push(element_from(code, segments[i + 1], ref_year)?);
        i += 2;
    }

    for param in query.split('&') {
        if param.is_empty() {
            continue;
        }
        let (key, value) = match param.split_once('=') {
            Some(kv) => kv,
            None => (param, ""),
        };
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        out.push(element_from(key, value, ref_year)?);
    }
    Ok(out)
}

/// Build a GS1 Digital Link URI from (AI, value) pairs.
/// The first primary key found (01, then 00, then 414) goes in the path.
pub fn build(pairs: &[(String, String)], base: &str, ref_year: u32) -> Result<String, String> {
    // Check every value with the element string rules first.
    element::build(pairs, ref_year)?;
    if !(base.starts_with("https://") || base.starts_with("http://")) {
        return Err(format!("base URI '{}' must start with http:// or https://", base));
    }
    let mut primary_idx: Option<usize> = None;
    for key in PRIMARY_KEYS {
        if let Some(p) = pairs.iter().position(|x| x.0 == *key) {
            primary_idx = Some(p);
            break;
        }
    }
    let primary_idx = match primary_idx {
        Some(p) => p,
        None => return Err("a Digital Link needs a primary key: AI 01, 00 or 414".to_string()),
    };
    let mut used = vec![false; pairs.len()];
    used[primary_idx] = true;
    let primary = pairs[primary_idx].0.as_str();
    let mut uri = base.trim_end_matches('/').to_string();
    uri.push_str(&format!("/{}/{}", primary, percent_encode(&pairs[primary_idx].1)));
    for q in qualifiers(primary) {
        if let Some(p) = pairs.iter().position(|x| x.0 == *q) {
            used[p] = true;
            uri.push_str(&format!("/{}/{}", q, percent_encode(&pairs[p].1)));
        }
    }
    let mut query: Vec<String> = Vec::new();
    for (i, pair) in pairs.iter().enumerate() {
        if !used[i] {
            query.push(format!("{}={}", pair.0, percent_encode(&pair.1)));
        }
    }
    if !query.is_empty() {
        uri.push('?');
        uri.push_str(&query.join("&"));
    }
    Ok(uri)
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

    fn as_pairs(v: &[Element]) -> Vec<(String, String)> {
        v.iter()
            .map(|e| (e.def.code.to_string(), e.value.clone()))
            .collect()
    }

    #[test]
    fn percent_round_trip() {
        assert_eq!(percent_encode("LOT/1 A&B"), "LOT%2F1%20A%26B");
        assert_eq!(percent_decode("LOT%2F1%20A%26B").unwrap(), "LOT/1 A&B");
        assert_eq!(percent_decode("a+b%2f").unwrap(), "a+b/");
        assert!(percent_decode("bad%2").is_err());
        assert!(percent_decode("bad%").is_err());
        assert!(percent_decode("bad%ZZ").is_err());
    }

    #[test]
    fn builds_path_and_query() {
        let uri = build(
            &pairs(&[
                ("17", "271130"),
                ("21", "SN/7"),
                ("01", "12000000000012"),
                ("10", "LOT-1"),
                ("3103", "000500"),
            ]),
            DEFAULT_BASE,
            Y,
        )
        .unwrap();
        assert_eq!(
            uri,
            "https://id.example.com/01/12000000000012/10/LOT-1/21/SN%2F7?17=271130&3103=000500"
        );
    }

    #[test]
    fn builds_sscc_and_gln_links() {
        let uri = build(&pairs(&[("00", "002000000000000011"), ("10", "L1")]), "https://x.example/", Y);
        // 10 is not a path qualifier for 00, so it goes in the query.
        assert_eq!(uri.unwrap(), "https://x.example/00/002000000000000011?10=L1");
        let uri = build(&pairs(&[("414", "0200000000011")]), DEFAULT_BASE, Y).unwrap();
        assert_eq!(uri, "https://id.example.com/414/0200000000011");
    }

    #[test]
    fn build_rejects_bad_input() {
        assert!(build(&pairs(&[("10", "L1")]), DEFAULT_BASE, Y).is_err()); // no primary key
        assert!(build(&pairs(&[("01", "12000000000013")]), DEFAULT_BASE, Y).is_err());
        assert!(build(&pairs(&[("01", "12000000000012")]), "ftp://x", Y).is_err());
    }

    #[test]
    fn parses_path_and_query() {
        let v = parse(
            "https://id.example.com/01/12000000000012/10/LOT-1/21/SN%2F7?17=271130&linkType=all&3103=000500#top",
            Y,
        )
        .unwrap();
        assert_eq!(
            as_pairs(&v),
            pairs(&[
                ("01", "12000000000012"),
                ("10", "LOT-1"),
                ("21", "SN/7"),
                ("17", "271130"),
                ("3103", "000500"),
            ])
        );
    }

    #[test]
    fn parses_with_path_prefix_and_short_gtin() {
        let v = parse("https://shop.example.com/products/item/01/2000000000015", Y).unwrap();
        assert_eq!(as_pairs(&v), pairs(&[("01", "02000000000015")]));
    }

    #[test]
    fn build_then_parse_round_trip() {
        let input = pairs(&[
            ("01", "12000000000012"),
            ("10", "LOT 9/A"),
            ("21", "SN-1"),
            ("17", "271130"),
            ("400", "PO&77"),
        ]);
        // A space is not in character set 82, so this value is rejected.
        assert!(build(&input, DEFAULT_BASE, Y).is_err());
        let input = pairs(&[
            ("01", "12000000000012"),
            ("10", "LOT9/A"),
            ("21", "SN-1"),
            ("17", "271130"),
            ("400", "PO&77"),
        ]);
        let uri = build(&input, DEFAULT_BASE, Y).unwrap();
        assert_eq!(as_pairs(&parse(&uri, Y).unwrap()), input);
    }

    #[test]
    fn parse_rejects_bad_uris() {
        assert!(parse("id.example.com/01/12000000000012", Y).is_err()); // no scheme
        assert!(parse("https://id.example.com", Y).is_err()); // no path
        assert!(parse("https://id.example.com/10/LOT-1", Y).is_err()); // no primary key
        assert!(parse("https://id.example.com/01/12000000000013", Y).is_err()); // check digit
        assert!(parse("https://id.example.com/01/12000000000012/21/S/10/L", Y).is_err()); // order
        assert!(parse("https://id.example.com/00/002000000000000011/10/L", Y).is_err());
        assert!(parse("https://id.example.com/01/12000000000012?99=X", Y).is_err());
        assert!(parse("https://id.example.com/01/12000000000012?17=271332", Y).is_err());
    }

    // ---- Round 2: qualifiers 22 and 254 ----

    #[test]
    fn dl_build_and_parse_ai_22() {
        let input = pairs(&[
            ("01", "12000000000012"),
            ("22", "DEMO-CPV-1"),
            ("10", "LOT-1"),
            ("21", "SN-1"),
        ]);
        let uri = build(&input, DEFAULT_BASE, Y).unwrap();
        assert_eq!(uri, "https://id.example.com/01/12000000000012/22/DEMO-CPV-1/10/LOT-1/21/SN-1");
        assert_eq!(as_pairs(&parse(&uri, Y).unwrap()), input);
    }

    #[test]
    fn dl_build_and_parse_ai_254() {
        let input = pairs(&[("414", "0200000000011"), ("254", "DEMO-EXT-1")]);
        let uri = build(&input, DEFAULT_BASE, Y).unwrap();
        assert_eq!(uri, "https://id.example.com/414/0200000000011/254/DEMO-EXT-1");
        assert_eq!(as_pairs(&parse(&uri, Y).unwrap()), input);
        // 254 is a qualifier of 414 only: after 01 it goes in the query string.
        let uri = build(&pairs(&[("01", "12000000000012"), ("254", "E1")]), DEFAULT_BASE, Y).unwrap();
        assert_eq!(uri, "https://id.example.com/01/12000000000012?254=E1");
        assert!(parse("https://id.example.com/01/12000000000012/254/E1", Y).is_err());
    }

    #[test]
    fn dl_qualifier_order() {
        // Input order does not matter: the path is always 22, 10, 21.
        let uri = build(
            &pairs(&[("21", "SN-1"), ("10", "LOT-1"), ("17", "271130"), ("22", "CPV-1"), ("01", "12000000000012")]),
            DEFAULT_BASE,
            Y,
        )
        .unwrap();
        assert_eq!(uri, "https://id.example.com/01/12000000000012/22/CPV-1/10/LOT-1/21/SN-1?17=271130");
        // In the path, 22 must come before 10 and 21.
        let err = parse("https://id.example.com/01/12000000000012/10/LOT-1/22/CPV-1", Y).unwrap_err();
        assert_eq!(err, "AI (22) is not allowed in the path after AI (01); allowed in order: 22, 10, 21");
        let err = parse("https://id.example.com/414/0200000000011/22/CPV-1", Y).unwrap_err();
        assert_eq!(err, "AI (22) is not allowed in the path after AI (414); allowed in order: 254");
    }

    #[test]
    fn dl_percent_encoding_in_22() {
        let input = pairs(&[("01", "12000000000012"), ("22", "CPV/1&A")]);
        let uri = build(&input, DEFAULT_BASE, Y).unwrap();
        assert_eq!(uri, "https://id.example.com/01/12000000000012/22/CPV%2F1%26A");
        assert_eq!(as_pairs(&parse(&uri, Y).unwrap()), input);
    }

    #[test]
    fn dl_unknown_order_in_query_still_parses() {
        // The query string has no fixed order, and non-AI keys are ignored.
        let v = parse(
            "https://id.example.com/01/12000000000012?linkType=all&21=SN-1&17=271130&22=CPV-1&10=LOT-1",
            Y,
        )
        .unwrap();
        assert_eq!(
            as_pairs(&v),
            pairs(&[("01", "12000000000012"), ("21", "SN-1"), ("17", "271130"), ("22", "CPV-1"), ("10", "LOT-1")])
        );
    }

    #[test]
    fn dl_old_01_10_21_text_unchanged() {
        let uri = build(
            &pairs(&[("01", "12000000000012"), ("10", "DEMO-LOT-1001"), ("17", "271130"), ("21", "DEMO-SN-0042")]),
            DEFAULT_BASE,
            Y,
        )
        .unwrap();
        assert_eq!(uri, "https://id.example.com/01/12000000000012/10/DEMO-LOT-1001/21/DEMO-SN-0042?17=271130");
    }
}
