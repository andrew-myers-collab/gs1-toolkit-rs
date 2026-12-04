//! GS1 logistics toolkit.
//!
//! - `check_digit`: GS1 mod-10 check digits for GTIN-8/12/13/14 and SSCC-18.
//! - `sscc`: build SSCC-18 codes from an extension digit, a company prefix and a serial.
//! - `date`: YYMMDD date rules (century rule, day "00").
//! - `ai`: the supported application identifiers (AIs).
//! - `element`: parse and build GS1-128 element strings, plus human-readable output.
//! - `rules`: AI association rules (for example, AI 02 requires AI 37).
//! - `dl`: GS1 Digital Link URIs, parse and build.
//! - `code128`: GS1-128 barcode symbol values, SVG output, and decode of symbol values.
//! - `report`, `json`: check results for one input or a file, as text, JSON or CSV.
//! - `error`: `Gs1Error`, a typed error for `check_digit::validate_typed` and `element::parse_typed`.
//!
//! Rules follow the public GS1 General Specifications. Standard library only.

pub mod ai;
pub mod check_digit;
pub mod code128;
pub mod date;
pub mod dl;
pub mod element;
pub mod error;
pub mod json;
pub mod report;
pub mod rules;
pub mod sscc;

pub use element::{build, describe, parse, parse_hri, parse_raw, Built, Element, GS};
pub use error::Gs1Error;
