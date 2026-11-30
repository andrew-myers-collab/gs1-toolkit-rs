# gs1-toolkit-rs

Warehouse and shipping software reads and writes GS1 data every day: GTINs on cases, SSCCs on
pallets, and GS1-128 element strings that carry lot, expiry, serial, count and weight. Small
mistakes in this data (a wrong check digit, a missing FNC1 separator, a 30 February expiry) pass
through systems and fail later at a scanner or a trading partner. This project is a small Rust
library and CLI that checks, builds and explains this data by the rules of the public GS1 General
Specifications. It uses the Rust standard library only, with zero crates.

## Quick start

```sh
git clone <this repo>
cd gs1-toolkit-rs
cargo run --quiet -- demo                 # one-command demo on built-in sample data
cargo run --quiet -- check 2000000000015  # validate a GTIN or SSCC
cargo run --quiet -- parse "(01)12000000000012(17)271130(10)LOT-1"
cargo test                                # unit + CLI integration tests
```

## Commands

| Command | What it does |
|---|---|
| `gs1 check <code>...` | Validate GTIN-8/12/13/14 or SSCC-18 (length + mod-10 check digit) |
| `gs1 check-digit <digits>...` | Add the check digit to a code body |
| `gs1 sscc --prefix P --serial N [--ext D] [--count C]` | Build SSCC-18 codes |
| `gs1 parse [--ref-year YYYY] <data>...` | Parse element strings and print one line per AI |
| `gs1 build [--ref-year YYYY] AI=value...` | Build an element string, with FNC1 only where needed |
| `gs1 demo` | Run all of the above on `samples/labels.txt` |

Input forms for `parse`: the human-readable form `(01)...(10)...`, or raw scanner data. In raw
data, write FNC1 as `<GS>` or send the real 0x1D byte. A leading symbology identifier
(`]C1`, `]e0`, `]d2`, `]Q3`, `]J1`) is removed. Exit codes: 0 = valid, 1 = invalid data, 2 = usage error.

## Sample output

Expected output of `cargo run --quiet -- demo`, traced by hand from the code. It was not
captured from a real run (see Limits).

```text
== GS1 toolkit demo (synthetic data, reference year 2026) ==

-- Check digits --
20000011  GTIN-8  OK
200000000011  GTIN-12  OK
2000000000015  GTIN-13  OK
12000000000012  GTIN-14  OK
2000000000016  INVALID  GTIN-13 check digit is wrong: expected 5, found 6

-- SSCC builder (extension 0, prefix 0200000, serials 1-3) --
002000000000000011
002000000000000028
002000000000000035

-- Parse sample labels --
Input: (00)002000000000000011
  (00) SSCC: 002000000000000011 -> extension 0, check digit 1 OK
Input: (01)12000000000012(17)271130(10)DEMO-LOT-1001(37)24(3102)001250
  (01) GTIN: 12000000000012 -> indicator 1, check digit 2 OK
  (17) USE BY OR EXPIRY: 271130 -> 2027-11-30
  (10) BATCH/LOT: DEMO-LOT-1001
  (37) COUNT: 24 -> 24 units
  (3102) NET WEIGHT (kg): 001250 -> 12.50 kg
Input: ]C10112000000000029<GS>10DEMO-LOT-1002<GS>21DEMO-SN-0001<GS>11261015
  (01) GTIN: 12000000000029 -> indicator 1, check digit 9 OK
  (10) BATCH/LOT: DEMO-LOT-1002
  (21) SERIAL: DEMO-SN-0001
  (11) PROD DATE: 261015 -> 2026-10-15
Input: (01)12000000000012(15)270600
  (01) GTIN: 12000000000012 -> indicator 1, check digit 2 OK
  (15) BEST BEFORE or BEST BY: 270600 -> 2027-06 (day not given, last day 30)
Input: (01)12000000000013
  ERROR: AI (01) GTIN: '12000000000013' has a wrong check digit; expected 2
Input: (17)270230
  ERROR: AI (17) USE BY OR EXPIRY: date '270230' has day 30; 2027-02 has 28 days
Input: 10DEMO-LOT-WITHOUT-FNC1-SEPARATOR17271130
  ERROR: AI (10) BATCH/LOT: value 'DEMO-LOT-WITHOUT-FNC1-SEPARATOR17271130' has 39 characters; it must have 1 to 20

-- Build an element string --
HRI:  (01)12000000000012(10)DEMO-LOT-1001(17)271130(21)DEMO-SN-0042
Raw:  011200000000001210DEMO-LOT-1001<GS>1727113021DEMO-SN-0042
```

## Design notes

- **Check digit.** One function, `check_digit::compute`, serves every key: weights 3, 1, 3, 1 ...
  from the right, then `(10 - sum % 10) % 10`.
- **AI table.** `src/ai.rs` holds one row per AI: code, data title, min/max length, character
  rule, and the GS1 "predefined length" flag. The parser and the builder both read this table.
- **FNC1.** The parser reads a fixed number of characters for predefined-length AIs (00, 01, 11, 15,
  17, 310n) and reads to the next GS for the others (10, 21, 37). The builder adds GS only after a
  variable-length value that is not last. A GS after a fixed-length value is accepted on input.
- **Dates.** YYMMDD uses the GS1 century rule (section 7.12) against a reference year. The CLI uses
  the current year; `--ref-year` and the demo fix it so that output is repeatable. Day `00` is
  accepted and shown as month-only. Real calendar checks include leap years.
- **Characters.** AIs 10 and 21 accept GS1 AI encodable character set 82 only.
- **Errors.** Functions return `Result<_, String>` with a message that names the AI and the rule.
  This keeps the code small; a typed error enum is a possible later step.
- **Layout.** `src/lib.rs` (library), `src/main.rs` (CLI), unit tests next to the code,
  CLI tests in `tests/cli.rs`, sample data in `samples/labels.txt`.

## Supported application identifiers

| AI | Data title | Format |
|---|---|---|
| 00 | SSCC | N18 with check digit |
| 01 | GTIN | N14 with check digit |
| 10 | BATCH/LOT | X..20, FNC1 |
| 11 | PROD DATE | N6 YYMMDD |
| 15 | BEST BEFORE or BEST BY | N6 YYMMDD |
| 17 | USE BY OR EXPIRY | N6 YYMMDD |
| 21 | SERIAL | X..20, FNC1 |
| 37 | COUNT | N..8, FNC1 |
| 3100-3105 | NET WEIGHT (kg) | N6, last AI digit = decimal places |

## Limits

- **Not compiled by the author.** No Rust toolchain was on the build computer. The code, the
  unit tests and the CLI tests were written and re-read by hand. GitHub Actions
  (`.github/workflows/ci.yml`) is the first place where `cargo build` and `cargo test` run.
  The check-digit and date test vectors were cross-checked with an independent script.
- Only the AIs in the table above. Other AIs are rejected as "unknown or unsupported".
- In the human-readable form, a value that contains `(` cannot be parsed. Use the raw form.
- No barcode image encoding or decoding; the input is the decoded text.
- The GS1 rules for mandatory and invalid AI combinations are not checked. Each AI is
  checked on its own.
- `sscc` accepts a company prefix of 4 to 12 digits; it does not check prefix ownership.

## Data

All data in this repository is synthetic. The sample keys use the GS1 restricted-circulation
number ranges (prefix 02x / 2xx), which are not assigned to any company. Lot and serial values
such as `DEMO-LOT-1001` are invented.

## License

MIT. See `LICENSE`.
