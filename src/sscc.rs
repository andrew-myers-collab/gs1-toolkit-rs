//! SSCC-18 builder.
//!
//! Layout: extension digit (1) + GS1 company prefix + serial reference = 17 digits,
//! then 1 check digit.

use crate::check_digit;

/// Build one SSCC-18. The serial is padded with zeros on the left.
pub fn build(extension: u8, company_prefix: &str, serial: u64) -> Result<String, String> {
    if extension > 9 {
        return Err(format!("extension digit must be 0-9, found {}", extension));
    }
    if !check_digit::all_digits(company_prefix) {
        return Err(format!(
            "company prefix '{}' must contain digits only",
            company_prefix
        ));
    }
    let plen = company_prefix.len();
    if plen < 4 || plen > 12 {
        return Err(format!(
            "company prefix must have 4 to 12 digits, found {}",
            plen
        ));
    }
    let width = 16 - plen;
    let serial_text = format!("{:0width$}", serial, width = width);
    if serial_text.len() > width {
        return Err(format!(
            "serial {} does not fit in {} digits for a {}-digit prefix",
            serial, width, plen
        ));
    }
    let body = format!("{}{}{}", extension, company_prefix, serial_text);
    check_digit::append(&body)
}

/// Build `count` SSCCs with serials `start`, `start + 1`, ...
pub fn build_range(
    extension: u8,
    company_prefix: &str,
    start: u64,
    count: u64,
) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for i in 0..count {
        let serial = match start.checked_add(i) {
            Some(s) => s,
            None => return Err("serial overflow".to_string()),
        };
        out.push(build(extension, company_prefix, serial)?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_known_sscc() {
        assert_eq!(build(0, "0200000", 1).unwrap(), "002000000000000011");
        assert_eq!(build(3, "0200000", 123456789).unwrap(), "302000001234567890");
    }

    #[test]
    fn builds_range() {
        let v = build_range(0, "0200000", 1, 3).unwrap();
        assert_eq!(
            v,
            vec![
                "002000000000000011".to_string(),
                "002000000000000028".to_string(),
                "002000000000000035".to_string()
            ]
        );
    }

    #[test]
    fn output_is_valid_sscc() {
        let s = build(7, "02000000", 4242).unwrap();
        assert_eq!(s.len(), 18);
        assert_eq!(check_digit::validate(&s).unwrap(), "SSCC-18");
    }

    #[test]
    fn rejects_bad_input() {
        assert!(build(10, "0200000", 1).is_err());
        assert!(build(0, "02A0000", 1).is_err());
        assert!(build(0, "020", 1).is_err());
        // A 7-digit prefix leaves 9 serial digits.
        assert!(build(0, "0200000", 1_000_000_000).is_err());
        assert!(build(0, "0200000", 999_999_999).is_ok());
    }
}
