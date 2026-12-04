//! GS1 mod-10 check digit (GS1 General Specifications, section 7.9).
//!
//! Weights start at 3 on the digit next to the check digit and then
//! alternate 3, 1, 3, 1 ... toward the left.

use crate::error::Gs1Error;

/// Return true when every byte is an ASCII digit and the string is not empty.
pub fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// Compute the check digit for `body` (the digits without the check digit).
pub fn compute(body: &str) -> Result<u8, String> {
    if !all_digits(body) {
        return Err(format!("'{}' must contain digits only", body));
    }
    let mut sum: u32 = 0;
    for (i, b) in body.bytes().rev().enumerate() {
        let d = (b - b'0') as u32;
        let weight = if i % 2 == 0 { 3 } else { 1 };
        sum += d * weight;
    }
    Ok(((10 - sum % 10) % 10) as u8)
}

/// Return `body` with its check digit added at the end.
pub fn append(body: &str) -> Result<String, String> {
    let cd = compute(body)?;
    Ok(format!("{}{}", body, cd))
}

/// Return true when the last digit of `full` is the correct check digit.
pub fn verify(full: &str) -> Result<bool, String> {
    if !all_digits(full) {
        return Err(format!("'{}' must contain digits only", full));
    }
    if full.len() < 2 {
        return Err("a code needs at least 2 digits".to_string());
    }
    let (body, last) = full.split_at(full.len() - 1);
    let expected = compute(body)?;
    let actual = last.as_bytes()[0] - b'0';
    Ok(expected == actual)
}

/// Name of the GS1 key for a code length, or None for an unknown length.
pub fn key_name(len: usize) -> Option<&'static str> {
    match len {
        8 => Some("GTIN-8"),
        12 => Some("GTIN-12"),
        13 => Some("GTIN-13"),
        14 => Some("GTIN-14"),
        18 => Some("SSCC-18"),
        _ => None,
    }
}

/// Validate a GTIN-8/12/13/14 or SSCC-18. Return the key name when valid.
pub fn validate(code: &str) -> Result<&'static str, String> {
    match validate_typed(code) {
        Ok(name) => Ok(name),
        Err(e) => Err(e.to_string()),
    }
}

/// Same as `validate`, but the error tells the kind of problem.
pub fn validate_typed(code: &str) -> Result<&'static str, Gs1Error> {
    if !all_digits(code) {
        return Err(Gs1Error::Syntax(format!("'{}' must contain digits only", code)));
    }
    let name = match key_name(code.len()) {
        Some(n) => n,
        None => {
            return Err(Gs1Error::Length(format!(
                "length {} is not a GTIN-8/12/13/14 or SSCC-18 length",
                code.len()
            )))
        }
    };
    let (body, last) = code.split_at(code.len() - 1);
    // The body has 7 or more digits here, so compute cannot fail.
    let expected = match compute(body) {
        Ok(d) => d,
        Err(e) => return Err(Gs1Error::Syntax(e)),
    };
    let actual = last.as_bytes()[0] - b'0';
    if expected == actual {
        Ok(name)
    } else {
        Err(Gs1Error::Check(format!(
            "{} check digit is wrong: expected {}, found {}",
            name, expected, last
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Vectors were cross-checked with an independent script.
    #[test]
    fn computes_known_check_digits() {
        assert_eq!(compute("2000001").unwrap(), 1);
        assert_eq!(compute("20000000001").unwrap(), 1);
        assert_eq!(compute("200000000001").unwrap(), 5);
        assert_eq!(compute("1200000000001").unwrap(), 2);
        assert_eq!(compute("1200000000002").unwrap(), 9);
        assert_eq!(compute("00200000000000001").unwrap(), 1);
        assert_eq!(compute("30200000123456789").unwrap(), 0);
    }

    #[test]
    fn validates_each_key_length() {
        assert_eq!(validate("20000011").unwrap(), "GTIN-8");
        assert_eq!(validate("200000000011").unwrap(), "GTIN-12");
        assert_eq!(validate("2000000000015").unwrap(), "GTIN-13");
        assert_eq!(validate("12000000000012").unwrap(), "GTIN-14");
        assert_eq!(validate("002000000000000011").unwrap(), "SSCC-18");
    }

    #[test]
    fn rejects_wrong_check_digit() {
        let err = validate("2000000000016").unwrap_err();
        assert!(err.contains("expected 5"), "{}", err);
        assert!(!verify("12000000000013").unwrap());
    }

    #[test]
    fn rejects_bad_input() {
        assert!(compute("").is_err());
        assert!(compute("12a4").is_err());
        assert!(validate("12345").is_err());
        assert!(verify("7").is_err());
    }

    #[test]
    fn append_adds_digit() {
        assert_eq!(append("200000000001").unwrap(), "2000000000015");
    }
}
