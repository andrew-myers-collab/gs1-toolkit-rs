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
}
