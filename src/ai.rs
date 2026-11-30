//! Supported GS1 application identifiers (AIs).
//!
//! Lengths, data titles and the "predefined length" flag come from the public
//! GS1 General Specifications. A predefined-length AI never needs an FNC1
//! separator after its value. All other AIs need FNC1 unless they are last.

/// How to check and show the value of an AI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 18 digits with a mod-10 check digit.
    Sscc,
    /// 14 digits with a mod-10 check digit.
    Gtin,
    /// GS1 AI encodable character set 82.
    Text,
    /// YYMMDD; day "00" is allowed.
    Date,
    /// Digits only.
    Count,
    /// Six digits; the number is the count of decimal places.
    WeightKg(u32),
}

/// One application identifier definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AiDef {
    pub code: &'static str,
    pub title: &'static str,
    pub min_len: usize,
    pub max_len: usize,
    /// True when the GS1 predefined-length table covers this AI (no FNC1 needed).
    pub predefined: bool,
    pub kind: Kind,
}

/// The AIs this toolkit supports.
pub static AIS: &[AiDef] = &[
    AiDef { code: "00", title: "SSCC", min_len: 18, max_len: 18, predefined: true, kind: Kind::Sscc },
    AiDef { code: "01", title: "GTIN", min_len: 14, max_len: 14, predefined: true, kind: Kind::Gtin },
    AiDef { code: "10", title: "BATCH/LOT", min_len: 1, max_len: 20, predefined: false, kind: Kind::Text },
    AiDef { code: "11", title: "PROD DATE", min_len: 6, max_len: 6, predefined: true, kind: Kind::Date },
    AiDef { code: "15", title: "BEST BEFORE or BEST BY", min_len: 6, max_len: 6, predefined: true, kind: Kind::Date },
    AiDef { code: "17", title: "USE BY OR EXPIRY", min_len: 6, max_len: 6, predefined: true, kind: Kind::Date },
    AiDef { code: "21", title: "SERIAL", min_len: 1, max_len: 20, predefined: false, kind: Kind::Text },
    AiDef { code: "37", title: "COUNT", min_len: 1, max_len: 8, predefined: false, kind: Kind::Count },
    AiDef { code: "3100", title: "NET WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(0) },
    AiDef { code: "3101", title: "NET WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(1) },
    AiDef { code: "3102", title: "NET WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(2) },
    AiDef { code: "3103", title: "NET WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(3) },
    AiDef { code: "3104", title: "NET WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(4) },
    AiDef { code: "3105", title: "NET WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(5) },
];

/// Find an AI by its exact code, for example "01" or "3102".
pub fn lookup(code: &str) -> Option<&'static AiDef> {
    AIS.iter().find(|d| d.code == code)
}

/// Find the AI at the start of `data`. No supported code is a prefix of another.
pub fn match_prefix(data: &str) -> Option<&'static AiDef> {
    AIS.iter().find(|d| data.starts_with(d.code))
}

/// Return true when `c` is in GS1 AI encodable character set 82.
pub fn is_cset82(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(
            c,
            '!' | '"' | '%' | '&' | '\'' | '(' | ')' | '*' | '+' | ',' | '-' | '.' | '/'
                | ':' | ';' | '<' | '=' | '>' | '?' | '_'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_finds_codes() {
        assert_eq!(lookup("01").unwrap().max_len, 14);
        assert_eq!(lookup("3103").unwrap().kind, Kind::WeightKg(3));
        assert!(lookup("3106").is_none());
        assert!(lookup("99").is_none());
    }

    #[test]
    fn no_code_is_prefix_of_another() {
        for a in AIS {
            for b in AIS {
                if a.code != b.code {
                    assert!(!b.code.starts_with(a.code), "{} / {}", a.code, b.code);
                }
            }
        }
    }

    #[test]
    fn match_prefix_reads_start() {
        assert_eq!(match_prefix("3102001250").unwrap().code, "3102");
        assert_eq!(match_prefix("10ABC").unwrap().code, "10");
        assert!(match_prefix("9912").is_none());
    }

    #[test]
    fn cset82_members() {
        assert!(is_cset82('A'));
        assert!(is_cset82('z'));
        assert!(is_cset82('7'));
        assert!(is_cset82('-'));
        assert!(!is_cset82(' '));
        assert!(!is_cset82('#'));
        assert!(!is_cset82('\u{1d}'));
        assert!(!is_cset82('\u{e9}'));
    }
}
