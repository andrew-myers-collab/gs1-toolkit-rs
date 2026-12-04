//! A typed error for callers that want to act on the kind of problem.
//!
//! Most public functions still return `Result<_, String>`. The `_typed`
//! variants (`check_digit::validate_typed`, `element::parse_typed`) return
//! `Gs1Error`. `Display` gives the exact text of the old `String` error.

use std::fmt;

/// The kind of a GS1 data problem. Each variant holds the full message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gs1Error {
    /// A wrong check digit.
    Check(String),
    /// A value or code with a length that is not allowed.
    Length(String),
    /// Bad characters, a bad date or time, an unknown AI, or bad structure.
    Syntax(String),
    /// A broken AI association rule.
    Rule(String),
}

impl Gs1Error {
    /// The message text, the same as the old `String` error.
    pub fn message(&self) -> &str {
        match self {
            Gs1Error::Check(m) => m.as_str(),
            Gs1Error::Length(m) => m.as_str(),
            Gs1Error::Syntax(m) => m.as_str(),
            Gs1Error::Rule(m) => m.as_str(),
        }
    }
}

impl fmt::Display for Gs1Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.message())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{check_digit, element, rules};

    const Y: u32 = 2026;

    #[test]
    fn error_display_equals_old_check_digit_text() {
        for code in ["2000000000016", "12345", "12a4"] {
            let old = check_digit::validate(code).unwrap_err();
            let typed = check_digit::validate_typed(code).unwrap_err();
            assert_eq!(typed.to_string(), old, "{}", code);
        }
        assert_eq!(
            check_digit::validate_typed("2000000000016").unwrap_err().to_string(),
            "GTIN-13 check digit is wrong: expected 5, found 6"
        );
        assert_eq!(check_digit::validate_typed("2000000000015").unwrap(), "GTIN-13");
    }

    #[test]
    fn error_display_equals_old_parse_text() {
        for input in ["(01)12000000000013", "(30)123456789", "(42)X", "(17)270230", "(01)1200", "10AB<GS>(", ""] {
            let old = element::parse(input, Y).unwrap_err();
            let typed = element::parse_typed(input, Y).unwrap_err();
            assert_eq!(typed.to_string(), old, "{}", input);
            assert_eq!(typed.message(), old.as_str(), "{}", input);
        }
        assert_eq!(element::parse_typed("(10)LOT-1", Y).unwrap(), element::parse("(10)LOT-1", Y).unwrap());
    }

    #[test]
    fn error_variant_per_case() {
        // Check digit.
        assert!(matches!(check_digit::validate_typed("2000000000016"), Err(Gs1Error::Check(_))));
        assert!(matches!(element::parse_typed("(01)12000000000013", Y), Err(Gs1Error::Check(_))));
        assert!(matches!(element::parse_typed("(414)0200000000012", Y), Err(Gs1Error::Check(_))));
        // Length.
        assert!(matches!(check_digit::validate_typed("12345"), Err(Gs1Error::Length(_))));
        assert!(matches!(element::parse_typed("(30)123456789", Y), Err(Gs1Error::Length(_))));
        assert!(matches!(element::parse_typed("01120000", Y), Err(Gs1Error::Length(_))));
        // Syntax.
        assert!(matches!(check_digit::validate_typed("12a4"), Err(Gs1Error::Syntax(_))));
        assert!(matches!(element::parse_typed("(42)X", Y), Err(Gs1Error::Syntax(_))));
        assert!(matches!(element::parse_typed("(17)270230", Y), Err(Gs1Error::Syntax(_))));
        assert!(matches!(element::parse_typed("(10)LOT A", Y), Err(Gs1Error::Syntax(_))));
        assert!(matches!(element::parse_typed("(10)AB\\x", Y), Err(Gs1Error::Syntax(_))));
    }

    #[test]
    fn error_rule_variant_keeps_rule_text() {
        let problems = rules::check(&element::parse("(01)12000000000012(37)24", Y).unwrap());
        assert_eq!(problems.len(), 1);
        let e = Gs1Error::Rule(problems[0].clone());
        assert_eq!(e.to_string(), "AI (37) COUNT requires AI (02)");
        assert_eq!(e.to_string(), problems[0]);
    }
}
