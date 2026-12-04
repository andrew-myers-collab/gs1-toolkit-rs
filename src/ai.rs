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
    /// Six digits in pounds; the number is the count of decimal places.
    WeightLb(u32),
    /// GLN: 13 digits with a mod-10 check digit.
    Gln,
    /// Digits only, shown without a unit.
    Digits,
    /// YYMMDDhhmm; the day must be given, hour 00-23, minute 00-59.
    DateTime,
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
    AiDef { code: "02", title: "CONTENT", min_len: 14, max_len: 14, predefined: true, kind: Kind::Gtin },
    AiDef { code: "10", title: "BATCH/LOT", min_len: 1, max_len: 20, predefined: false, kind: Kind::Text },
    AiDef { code: "11", title: "PROD DATE", min_len: 6, max_len: 6, predefined: true, kind: Kind::Date },
    AiDef { code: "13", title: "PACK DATE", min_len: 6, max_len: 6, predefined: true, kind: Kind::Date },
    AiDef { code: "15", title: "BEST BEFORE or BEST BY", min_len: 6, max_len: 6, predefined: true, kind: Kind::Date },
    AiDef { code: "17", title: "USE BY OR EXPIRY", min_len: 6, max_len: 6, predefined: true, kind: Kind::Date },
    AiDef { code: "20", title: "VARIANT", min_len: 2, max_len: 2, predefined: true, kind: Kind::Digits },
    AiDef { code: "21", title: "SERIAL", min_len: 1, max_len: 20, predefined: false, kind: Kind::Text },
    AiDef { code: "240", title: "ADDITIONAL ID", min_len: 1, max_len: 30, predefined: false, kind: Kind::Text },
    AiDef { code: "241", title: "CUST. PART No.", min_len: 1, max_len: 30, predefined: false, kind: Kind::Text },
    AiDef { code: "37", title: "COUNT", min_len: 1, max_len: 8, predefined: false, kind: Kind::Count },
    AiDef { code: "400", title: "ORDER NUMBER", min_len: 1, max_len: 30, predefined: false, kind: Kind::Text },
    AiDef { code: "410", title: "SHIP TO LOC", min_len: 13, max_len: 13, predefined: true, kind: Kind::Gln },
    AiDef { code: "411", title: "BILL TO", min_len: 13, max_len: 13, predefined: true, kind: Kind::Gln },
    AiDef { code: "412", title: "PURCHASE FROM", min_len: 13, max_len: 13, predefined: true, kind: Kind::Gln },
    AiDef { code: "413", title: "SHIP FOR LOC", min_len: 13, max_len: 13, predefined: true, kind: Kind::Gln },
    AiDef { code: "414", title: "LOC No.", min_len: 13, max_len: 13, predefined: true, kind: Kind::Gln },
    AiDef { code: "420", title: "SHIP TO POST", min_len: 1, max_len: 20, predefined: false, kind: Kind::Text },
    AiDef { code: "3100", title: "NET WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(0) },
    AiDef { code: "3101", title: "NET WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(1) },
    AiDef { code: "3102", title: "NET WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(2) },
    AiDef { code: "3103", title: "NET WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(3) },
    AiDef { code: "3104", title: "NET WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(4) },
    AiDef { code: "3105", title: "NET WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(5) },
    AiDef { code: "3200", title: "NET WEIGHT (lb)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightLb(0) },
    AiDef { code: "3201", title: "NET WEIGHT (lb)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightLb(1) },
    AiDef { code: "3202", title: "NET WEIGHT (lb)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightLb(2) },
    AiDef { code: "3203", title: "NET WEIGHT (lb)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightLb(3) },
    AiDef { code: "3204", title: "NET WEIGHT (lb)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightLb(4) },
    AiDef { code: "3205", title: "NET WEIGHT (lb)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightLb(5) },
    AiDef { code: "3300", title: "GROSS WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(0) },
    AiDef { code: "3301", title: "GROSS WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(1) },
    AiDef { code: "3302", title: "GROSS WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(2) },
    AiDef { code: "3303", title: "GROSS WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(3) },
    AiDef { code: "3304", title: "GROSS WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(4) },
    AiDef { code: "3305", title: "GROSS WEIGHT (kg)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightKg(5) },
    // Round 1 additions, checked against GS1 General Specifications Release 26.0.
    AiDef { code: "30", title: "VAR. COUNT", min_len: 1, max_len: 8, predefined: false, kind: Kind::Count },
    AiDef { code: "3400", title: "GROSS WEIGHT (lb)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightLb(0) },
    AiDef { code: "3401", title: "GROSS WEIGHT (lb)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightLb(1) },
    AiDef { code: "3402", title: "GROSS WEIGHT (lb)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightLb(2) },
    AiDef { code: "3403", title: "GROSS WEIGHT (lb)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightLb(3) },
    AiDef { code: "3404", title: "GROSS WEIGHT (lb)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightLb(4) },
    AiDef { code: "3405", title: "GROSS WEIGHT (lb)", min_len: 6, max_len: 6, predefined: true, kind: Kind::WeightLb(5) },
    AiDef { code: "7003", title: "EXPIRY TIME", min_len: 10, max_len: 10, predefined: false, kind: Kind::DateTime },
    // AI 99 is not in the table: the old tests use it as the example of an unknown AI.
    AiDef { code: "91", title: "INTERNAL", min_len: 1, max_len: 90, predefined: false, kind: Kind::Text },
    AiDef { code: "92", title: "INTERNAL", min_len: 1, max_len: 90, predefined: false, kind: Kind::Text },
    AiDef { code: "93", title: "INTERNAL", min_len: 1, max_len: 90, predefined: false, kind: Kind::Text },
    AiDef { code: "94", title: "INTERNAL", min_len: 1, max_len: 90, predefined: false, kind: Kind::Text },
    AiDef { code: "95", title: "INTERNAL", min_len: 1, max_len: 90, predefined: false, kind: Kind::Text },
    AiDef { code: "96", title: "INTERNAL", min_len: 1, max_len: 90, predefined: false, kind: Kind::Text },
    AiDef { code: "97", title: "INTERNAL", min_len: 1, max_len: 90, predefined: false, kind: Kind::Text },
    AiDef { code: "98", title: "INTERNAL", min_len: 1, max_len: 90, predefined: false, kind: Kind::Text },
    // Round 2 additions: Digital Link key qualifiers (Release 26.0: N2+X..20 and N3+X..20, FNC1).
    AiDef { code: "22", title: "CPV", min_len: 1, max_len: 20, predefined: false, kind: Kind::Text },
    AiDef { code: "254", title: "GLN EXTENSION COMPONENT", min_len: 1, max_len: 20, predefined: false, kind: Kind::Text },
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
    fn lookup_finds_new_codes() {
        assert_eq!(lookup("02").unwrap().kind, Kind::Gtin);
        assert_eq!(lookup("13").unwrap().title, "PACK DATE");
        assert_eq!(lookup("20").unwrap().max_len, 2);
        assert_eq!(lookup("240").unwrap().max_len, 30);
        assert_eq!(lookup("241").unwrap().max_len, 30);
        assert_eq!(lookup("400").unwrap().max_len, 30);
        assert_eq!(lookup("410").unwrap().kind, Kind::Gln);
        assert_eq!(lookup("414").unwrap().title, "LOC No.");
        assert_eq!(lookup("420").unwrap().max_len, 20);
        assert_eq!(lookup("3203").unwrap().kind, Kind::WeightLb(3));
        assert_eq!(lookup("3305").unwrap().kind, Kind::WeightKg(5));
        assert_eq!(lookup("3305").unwrap().title, "GROSS WEIGHT (kg)");
        assert!(lookup("3206").is_none());
        assert!(lookup("415").is_none());
    }

    #[test]
    fn predefined_flags_match_gs1_table() {
        // FNC1 is needed after 240, 241, 400 and 420; not after 02, 13, 20, 41x, 32xx, 33xx.
        for code in ["02", "13", "20", "410", "414", "3200", "3305"] {
            assert!(lookup(code).unwrap().predefined, "{}", code);
        }
        for code in ["240", "241", "400", "420"] {
            assert!(!lookup(code).unwrap().predefined, "{}", code);
        }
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
        assert_eq!(match_prefix("2401X").unwrap().code, "240");
        assert_eq!(match_prefix("4100200000000011").unwrap().code, "410");
        assert_eq!(match_prefix("2001").unwrap().code, "20");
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

    #[test]
    fn ai_lookup_finds_round1_codes() {
        let d = lookup("30").unwrap();
        assert_eq!((d.title, d.min_len, d.max_len, d.predefined, d.kind), ("VAR. COUNT", 1, 8, false, Kind::Count));
        for n in 0..6u32 {
            let d = lookup(&format!("340{}", n)).unwrap();
            assert_eq!((d.title, d.max_len, d.predefined, d.kind), ("GROSS WEIGHT (lb)", 6, true, Kind::WeightLb(n)));
        }
        assert!(lookup("3406").is_none());
        for code in ["91", "92", "93", "94", "95", "96", "97", "98"] {
            let d = lookup(code).unwrap();
            assert_eq!((d.title, d.max_len, d.predefined, d.kind), ("INTERNAL", 90, false, Kind::Text), "{}", code);
        }
        let d = lookup("7003").unwrap();
        assert_eq!((d.min_len, d.max_len, d.predefined, d.kind), (10, 10, false, Kind::DateTime));
        // Prefix lookup: 31, 32 and 33 match as before, and 34 now matches too.
        assert_eq!(match_prefix("3102001250").unwrap().code, "3102");
        assert_eq!(match_prefix("3205000500").unwrap().code, "3205");
        assert_eq!(match_prefix("3301012345").unwrap().code, "3301");
        assert_eq!(match_prefix("3403012345").unwrap().code, "3403");
        assert_eq!(match_prefix("3012").unwrap().code, "30");
        assert_eq!(match_prefix("70032611301430").unwrap().code, "7003");
        assert!(match_prefix("3406000000").is_none());
        assert!(match_prefix("7004").is_none());
    }

    #[test]
    fn ai_lookup_finds_round2_codes() {
        let d = lookup("22").unwrap();
        assert_eq!((d.title, d.min_len, d.max_len, d.predefined, d.kind), ("CPV", 1, 20, false, Kind::Text));
        let d = lookup("254").unwrap();
        assert_eq!(
            (d.title, d.min_len, d.max_len, d.predefined, d.kind),
            ("GLN EXTENSION COMPONENT", 1, 20, false, Kind::Text)
        );
        assert_eq!(match_prefix("22DEMO").unwrap().code, "22");
        assert_eq!(match_prefix("254DEMO").unwrap().code, "254");
        // The old neighbors still match as before.
        assert_eq!(match_prefix("2001").unwrap().code, "20");
        assert_eq!(match_prefix("21SN").unwrap().code, "21");
        assert_eq!(match_prefix("2401X").unwrap().code, "240");
        assert!(match_prefix("255X").is_none());
    }
}
