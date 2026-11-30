//! GS1 logistics toolkit.
//!
//! - `check_digit`: GS1 mod-10 check digits for GTIN-8/12/13/14 and SSCC-18.
//! - `sscc`: build SSCC-18 codes from an extension digit, a company prefix and a serial.
//! - `date`: YYMMDD date rules (century rule, day "00").
//! - `ai`: the supported application identifiers (AIs).
//! - `element`: parse and build GS1-128 element strings, plus human-readable output.
//!
//! Rules follow the public GS1 General Specifications. Standard library only.

pub mod ai;
pub mod check_digit;
pub mod date;
pub mod element;
pub mod sscc;

pub use element::{build, describe, parse, parse_hri, parse_raw, Built, Element, GS};
