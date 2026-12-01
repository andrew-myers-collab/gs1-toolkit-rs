//! GS1-128 barcode: Code 128 symbol values and an SVG image.
//!
//! The encoder uses code set C for pairs of digits and code set B for other
//! characters. FNC1 comes right after the start character (this marks the
//! symbol as GS1-128) and replaces each GS separator in the data.

/// Bar and space widths for symbol values 0-105, then the stop pattern (106).
/// Each pattern starts with a bar. Checked against an independent table.
pub const PATTERNS: [&str; 107] = [
    "212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212", "221213",
    "221312", "231212", "112232", "122132", "122231", "113222", "123122", "123221", "223211", "221132",
    "221231", "213212", "223112", "312131", "311222", "321122", "321221", "312212", "322112", "322211",
    "212123", "212321", "232121", "111323", "131123", "131321", "112313", "132113", "132311", "211313",
    "231113", "231311", "112133", "112331", "132131", "113123", "113321", "133121", "313121", "211331",
    "231131", "213113", "213311", "213131", "311123", "311321", "331121", "312113", "312311", "332111",
    "314111", "221411", "431111", "111224", "111422", "121124", "121421", "141122", "141221", "112214",
    "112412", "122114", "122411", "142112", "142211", "241211", "221114", "413111", "241112", "134111",
    "111242", "121142", "121241", "114212", "124112", "124211", "411212", "421112", "421211", "212141",
    "214121", "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311", "113141",
    "114131", "311141", "411131", "211412", "211214", "211232", "2331112",
];

pub const CODE_C: u8 = 99;
pub const CODE_B: u8 = 100;
pub const FNC1: u8 = 102;
pub const START_B: u8 = 104;
pub const START_C: u8 = 105;
pub const STOP: u8 = 106;

/// Count the digits from position `i`.
fn digit_run(chars: &[char], i: usize) -> usize {
    let mut n = 0;
    while i + n < chars.len() && chars[i + n].is_ascii_digit() {
        n += 1;
    }
    n
}

/// Encode raw GS1 data (GS = FNC1) into symbol values: start, FNC1, data,
/// check character and stop.
pub fn encode(raw: &str) -> Result<Vec<u8>, String> {
    let chars: Vec<char> = raw.chars().collect();
    if chars.is_empty() {
        return Err("no data to encode".to_string());
    }
    let mut set_c = digit_run(&chars, 0) >= 2;
    let mut out: Vec<u8> = Vec::new();
    out.push(if set_c { START_C } else { START_B });
    out.push(FNC1);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\u{1d}' {
            out.push(FNC1);
            i += 1;
        } else if set_c {
            if digit_run(&chars, i) >= 2 {
                let hi = chars[i] as u8 - b'0';
                let lo = chars[i + 1] as u8 - b'0';
                out.push(hi * 10 + lo);
                i += 2;
            } else {
                out.push(CODE_B);
                set_c = false;
            }
        } else {
            let run = digit_run(&chars, i);
            if run >= 4 && run % 2 == 0 {
                out.push(CODE_C);
                set_c = true;
            } else {
                let code = c as u32;
                if !(32..=126).contains(&code) {
                    return Err(format!(
                        "character {:?} cannot be encoded in Code 128 set B",
                        c
                    ));
                }
                out.push((code - 32) as u8);
                i += 1;
            }
        }
    }
    let mut sum: u32 = out[0] as u32;
    for (k, v) in out.iter().enumerate().skip(1) {
        sum += (*v as u32) * (k as u32);
    }
    out.push((sum % 103) as u8);
    out.push(STOP);
    Ok(out)
}

pub const START_A: u8 = 103;

/// Decode GS1-128 symbol values (as `encode` returns them) back into raw data.
///
/// The first value is a start code (103, 104 or 105), then FNC1, the data, the
/// check symbol and the stop symbol (106). Code sets B and C are decoded; code
/// set A and the other function characters are not. A later FNC1 becomes the
/// GS character (0x1D).
pub fn decode(values: &[u8]) -> Result<String, String> {
    for (k, v) in values.iter().enumerate() {
        if *v > STOP {
            return Err(format!("symbol value {} at position {} is above 106", v, k + 1));
        }
    }
    if values.is_empty() {
        return Err("no symbol values to decode".to_string());
    }
    let start = values[0];
    if start != START_A && start != START_B && start != START_C {
        return Err(format!(
            "the first value must be a start code (103, 104 or 105), found {}",
            start
        ));
    }
    let n = values.len();
    if n < 2 || values[n - 1] != STOP {
        return Err("the last value must be the stop symbol 106".to_string());
    }
    if n < 4 {
        return Err("no data between the start code and the check symbol".to_string());
    }
    let mut sum: u32 = start as u32;
    for (k, v) in values[..n - 2].iter().enumerate().skip(1) {
        sum += (*v as u32) * (k as u32);
    }
    let expected = (sum % 103) as u8;
    if values[n - 2] != expected {
        return Err(format!("check symbol is {}; expected {}", values[n - 2], expected));
    }
    if start == START_A {
        return Err("code set A is not supported".to_string());
    }
    if values[1] != FNC1 {
        return Err("not a GS1-128 symbol: FNC1 (102) must follow the start code".to_string());
    }
    let mut set_c = start == START_C;
    let mut out = String::new();
    // Data symbols start at index 2 (index 0 is the start code). Error positions count from 1.
    for (k, v) in values[..n - 2].iter().enumerate().skip(2) {
        let v = *v;
        if v == FNC1 {
            out.push('\u{1d}');
        } else if set_c && v < 100 {
            out.push_str(&format!("{:02}", v));
        } else if set_c && v == CODE_B {
            set_c = false;
        } else if !set_c && v < 95 {
            out.push((v + 32) as char);
        } else if !set_c && v == CODE_C {
            set_c = true;
        } else {
            return Err(format!(
                "symbol value {} at position {} is not supported in code set {}",
                v,
                k + 1,
                if set_c { "C" } else { "B" }
            ));
        }
    }
    Ok(out)
}

/// The bar and space widths of all symbols, joined.
pub fn widths(values: &[u8]) -> String {
    let mut s = String::new();
    for v in values {
        s.push_str(PATTERNS[*v as usize]);
    }
    s
}

/// Escape text for XML.
fn xml_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// Module width in SVG units.
const MODULE: u32 = 2;
/// Quiet zone on each side, in modules.
const QUIET: u32 = 10;
const BAR_HEIGHT: u32 = 80;
const TEXT_SPACE: u32 = 24;

/// Draw the symbol values as an SVG image with the human-readable line below.
pub fn svg(values: &[u8], hri: &str) -> String {
    let pattern = widths(values);
    let mut modules: u32 = 0;
    for b in pattern.bytes() {
        modules += (b - b'0') as u32;
    }
    let width = (modules + 2 * QUIET) * MODULE;
    let height = BAR_HEIGHT + TEXT_SPACE;
    let mut s = String::new();
    s.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n",
        width, height, width, height
    ));
    s.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#ffffff\"/>\n",
        width, height
    ));
    // Patterns alternate bar, space, bar ... and every symbol starts with a bar.
    let mut x = QUIET;
    let mut bar = true;
    for b in pattern.bytes() {
        let w = (b - b'0') as u32;
        if bar {
            s.push_str(&format!(
                "<rect x=\"{}\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#000000\"/>\n",
                x * MODULE,
                w * MODULE,
                BAR_HEIGHT
            ));
        }
        x += w;
        bar = !bar;
    }
    s.push_str(&format!(
        "<text x=\"{}\" y=\"{}\" font-family=\"monospace\" font-size=\"14\" text-anchor=\"middle\">{}</text>\n",
        width / 2,
        BAR_HEIGHT + 18,
        xml_escape(hri)
    ));
    s.push_str("</svg>\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum_widths(p: &str) -> u32 {
        p.bytes().map(|b| (b - b'0') as u32).sum()
    }

    #[test]
    fn table_is_well_formed() {
        for (i, p) in PATTERNS.iter().enumerate() {
            if i == 106 {
                assert_eq!(sum_widths(p), 13);
            } else {
                assert_eq!(p.len(), 6, "{}", i);
                assert_eq!(sum_widths(p), 11, "{}", i);
            }
            // Bars (even positions) always cover an even number of modules.
            let bars: u32 = p.bytes().step_by(2).map(|b| (b - b'0') as u32).sum();
            assert_eq!(bars % 2, 0, "{}", i);
            for q in PATTERNS.iter().skip(i + 1) {
                assert_ne!(p, q);
            }
        }
    }

    // Vectors were cross-checked with an independent script and decoder.
    #[test]
    fn encodes_digits_in_set_c() {
        assert_eq!(
            encode("0112000000000012").unwrap(),
            vec![105, 102, 1, 12, 0, 0, 0, 0, 0, 12, 44, 106]
        );
    }

    #[test]
    fn switches_to_set_b_for_text() {
        assert_eq!(encode("10AB").unwrap(), vec![105, 102, 10, 100, 33, 34, 5, 106]);
    }

    #[test]
    fn fnc1_separator_and_switch_back_to_c() {
        assert_eq!(
            encode("10A\u{1d}3724").unwrap(),
            vec![105, 102, 10, 100, 33, 102, 99, 37, 24, 51, 106]
        );
        // An odd digit run: one digit in set B, then set C.
        assert_eq!(
            encode("10A12345").unwrap(),
            vec![105, 102, 10, 100, 33, 17, 99, 23, 45, 5, 106]
        );
    }

    #[test]
    fn encodes_full_label() {
        let v = encode("011200000000001210DEMO-LOT-1001\u{1d}1727113021DEMO-SN-0042").unwrap();
        assert_eq!(
            v,
            vec![
                105, 102, 1, 12, 0, 0, 0, 0, 0, 12, 10, 100, 36, 37, 45, 47, 13, 44, 47, 52, 13, 99,
                10, 1, 102, 17, 27, 11, 30, 21, 100, 36, 37, 45, 47, 13, 51, 46, 13, 99, 0, 42, 90,
                106
            ]
        );
        assert_eq!(sum_widths(&widths(&v)), 486);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(encode("").is_err());
        assert!(encode("10\u{e9}").is_err());
        assert!(encode("10A\tB").is_err());
    }

    #[test]
    fn svg_has_bars_and_text() {
        let v = encode("10AB").unwrap();
        let s = svg(&v, "(10)AB<&>");
        assert!(s.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(s.ends_with("</svg>\n"));
        // 90 modules + 20 quiet modules, 2 units each.
        assert!(s.contains("width=\"220\" height=\"104\""), "{}", s);
        // 1 background rectangle + 3 bars per symbol + 4 bars in the stop pattern.
        let rects = s.matches("<rect ").count();
        assert_eq!(rects, 1 + 3 * 7 + 4);
        assert!(s.contains(">(10)AB&lt;&amp;&gt;</text>"), "{}", s);
        // The first bar starts after the quiet zone; start C (211232) is 2 modules wide.
        assert!(s.contains("<rect x=\"20\" y=\"0\" width=\"4\" height=\"80\""), "{}", s);
    }

    // ---- Round 1: decode ----

    /// The symbol values that `gs1 demo` prints.
    const DEMO_SYMBOLS: [u8; 44] = [
        105, 102, 1, 12, 0, 0, 0, 0, 0, 12, 10, 100, 36, 37, 45, 47, 13, 44, 47, 52, 13, 99, 10, 1,
        102, 17, 27, 11, 30, 21, 100, 36, 37, 45, 47, 13, 51, 46, 13, 99, 0, 42, 90, 106,
    ];

    #[test]
    fn code128_decode_demo_symbols() {
        assert_eq!(
            decode(&DEMO_SYMBOLS).unwrap(),
            "011200000000001210DEMO-LOT-1001\u{1d}1727113021DEMO-SN-0042"
        );
    }

    #[test]
    fn code128_decode_wrong_checksum() {
        let mut v = DEMO_SYMBOLS.to_vec();
        v[42] = 91;
        assert_eq!(decode(&v).unwrap_err(), "check symbol is 91; expected 90");
        // A changed data value also breaks the checksum.
        let mut v = DEMO_SYMBOLS.to_vec();
        v[2] = 2;
        assert!(decode(&v).unwrap_err().contains("expected"));
    }

    #[test]
    fn code128_decode_missing_stop() {
        let v = &DEMO_SYMBOLS[..43];
        assert_eq!(decode(v).unwrap_err(), "the last value must be the stop symbol 106");
        assert!(decode(&[105]).is_err());
        assert!(decode(&[]).is_err());
        // Start code and stop, but no data and no check symbol.
        assert!(decode(&[105, 1, 106]).is_err());
    }

    #[test]
    fn code128_decode_value_above_106() {
        let mut v = DEMO_SYMBOLS.to_vec();
        v[5] = 107;
        assert_eq!(decode(&v).unwrap_err(), "symbol value 107 at position 6 is above 106");
        // Other bad input: no start code, code set A, no FNC1 after the start code.
        assert!(decode(&[102, 1, 106]).unwrap_err().contains("start code"));
        // 103 + 102*1 + 16*2 = 237; 237 mod 103 = 31.
        assert_eq!(decode(&[103, 102, 16, 31, 106]).unwrap_err(), "code set A is not supported");
        // 104 + 33*1 = 137; 137 mod 103 = 34.
        assert!(decode(&[104, 33, 34, 106]).unwrap_err().contains("FNC1"));
    }

    #[test]
    fn code128_encode_decode_round_trip() {
        for raw in ["0112000000000012", "10A\u{1d}3724", "10A12345", "10AB", "00002000000000000011"] {
            let v = encode(raw).unwrap();
            assert_eq!(decode(&v).unwrap(), raw, "{:?}", v);
        }
    }
}
