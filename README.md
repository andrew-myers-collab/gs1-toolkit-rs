# gs1-toolkit-rs

[![ci](https://github.com/andrew-myers-collab/gs1-toolkit-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/andrew-myers-collab/gs1-toolkit-rs/actions/workflows/ci.yml)

Warehouse and shipping software reads and writes GS1 data every day: GTINs on cases, SSCCs on
pallets, and GS1-128 element strings that carry lot, expiry, serial, count and weight. Small
mistakes in this data (a wrong check digit, a missing FNC1 separator, a 30 February expiry) pass
through systems and fail later at a scanner or a trading partner. This project is a small Rust
library and CLI that checks, builds and explains this data by the rules of the public GS1 General
Specifications. It uses the Rust standard library only, with zero crates.

Reference edition: GS1 General Specifications, Release 26.0 (published January 2026). The AIs
and rules added in upgrade round 1 were checked against this edition. The tool checks the listed
rules only. It does not make a label or a system compliant.

## Quick start

```sh
git clone <this repo>
cd gs1-toolkit-rs
cargo run --quiet -- demo                 # one-command demo on built-in sample data
cargo run --quiet -- check 2000000000015  # validate a GTIN or SSCC
cargo run --quiet -- parse "(01)12000000000012(17)271130(10)LOT-1"
cargo run --quiet -- validate samples/batch.txt     # batch check with a summary
cargo run --quiet -- barcode --out label.svg 01=12000000000012 10=LOT-1
cargo test                                # 90 unit + 30 CLI integration tests
```

## Commands

| Command | What it does |
|---|---|
| `gs1 check <code>...` | Validate GTIN-8/12/13/14 or SSCC-18 (length + mod-10 check digit) |
| `gs1 check-digit <digits>...` | Add the check digit to a code body |
| `gs1 sscc --prefix P --serial N [--ext D] [--count C]` | Build SSCC-18 codes |
| `gs1 parse [--ref-year YYYY] [--rules] [--json] <data>...` | Parse element strings and print one line per AI |
| `gs1 build [--ref-year YYYY] AI=value...` | Build an element string, with FNC1 only where needed |
| `gs1 validate [--ref-year YYYY] [--no-rules] [--json] <file>` | Check each line of a file, then print a summary |
| `gs1 dl parse [--ref-year YYYY] [--json] <uri>...` | Parse GS1 Digital Link URIs |
| `gs1 dl build [--ref-year YYYY] [--base URI] AI=value...` | Build a GS1 Digital Link URI |
| `gs1 barcode [--ref-year YYYY] [--out FILE] AI=value...` | Draw a GS1-128 barcode as SVG |
| `gs1 decode-symbols [--ref-year YYYY] "<values>"` | Decode Code 128 symbol values, then parse the data |
| `gs1 demo` | Run all of the above on the built-in sample data |

Input forms for `parse`: the human-readable form `(01)...(10)...`, or raw scanner data. In raw
data, write FNC1 as `<GS>` or send the real 0x1D byte. A leading symbology identifier
(`]C1`, `]e0`, `]d2`, `]Q3`, `]J1`) is removed. Exit codes: 0 = valid, 1 = invalid data,
2 = usage error or a file that cannot be read or written.

## Parentheses in values

In the human-readable form, `\(` and `\)` are a literal `(` and `)` in a value, and `\\` is a
backslash. This applies to `parse`, `validate` and the values of `dl build`. A backslash before
any other character is an error that gives its position (counted from 0). Output stays unescaped:

```text
$ gs1 parse --ref-year 2026 "(01)12000000000012(10)LOT\(1\)"
Input: (01)12000000000012(10)LOT\(1\)
  (01) GTIN: 12000000000012 -> indicator 1, check digit 2 OK
  (10) BATCH/LOT: LOT(1)
```

An escaped backslash is read, but no supported AI accepts it: `\` is not in character set 82.

## Association rules

Some AIs are only valid together with other AIs. `parse --rules` and `validate` (on by default;
`--no-rules` turns it off) check this subset of the GS1 rules:

- AI 02 requires AI 37, and AI 37 requires AI 02.
- AIs 10, 11, 13, 15, 17, 20, 240, 241 and the trade measures 31nn/32nn require AI 01 or 02.
- AI 21 requires AI 01. The logistic measure 33nn requires AI 00, 01 or 02.
- AI 30 (variable count) and AI 7003 (expiry time) require AI 01 or 02. The gross weight in
  pounds 34nn requires AI 00 or 01, as in the Release 26.0 table. The table also lets AI 7003
  go with AI 03, which this toolkit does not support.
- AI 01 and AI 02 must not be used together.
- The same AI must not appear twice with different values.

`parse` without `--rules` keeps the old behavior: each AI is checked on its own. Rule problems
print as `RULE:` lines and give exit code 1.

## GS1 Digital Link

`gs1 dl build` puts the primary key in the URI path (01, else 00, else 414). After 01, the key
qualifiers 10 and 21 also go in the path, in that order. All other AIs go in the query string.
Values are percent-encoded. The default base is `https://id.example.com`; use `--base` for your own.

`gs1 dl parse` accepts a path prefix in front of the primary key, pads a GTIN-8/12/13 after 01
to 14 digits, ignores non-AI query keys such as `linkType`, and checks each value with the same
rules as `parse`.

## GS1-128 barcode (SVG)

`gs1 barcode` builds the element string, encodes it as Code 128 with FNC1 after the start
character, and writes an SVG image with the human-readable line under the bars. The encoder
uses code set C for digit pairs and code set B for other characters. FNC1 also replaces each
GS separator. The image uses a 2-unit module, a 10-module quiet zone on each side, and 80-unit
bars. Without `--out`, the SVG goes to standard output.

## Decode Code 128 symbol values

`gs1 decode-symbols` takes the symbol values that `barcode` encodes (one quoted list or separate
arguments). It checks the start code (103, 104 or 105), the check symbol
`(start + sum(i * value_i)) mod 103` and the stop symbol 106. It needs FNC1 right after the start
code, decodes code sets B and C, and reads each later FNC1 as `<GS>`. Then it prints the HRI and
the parse result. A bad symbol list gives exit code 1; a missing list or a value that is not a
number from 0 to 255 gives exit code 2. The library function is `code128::decode`.

```text
$ gs1 decode-symbols --ref-year 2026 "105 102 10 100 33 34 5 106"
HRI:  (10)AB
Input: 10AB
  (10) BATCH/LOT: AB
```

## JSON output

`parse --json` and `dl parse --json` print one JSON array with one object per input.
`validate --json` prints one object with the file name, a summary, and the same per-line objects.

```json
{"line":1,"input":"(01)12000000000012(10)LOT-1","valid":true,"elements":[
  {"ai":"01","title":"GTIN","value":"12000000000012","text":"(01) GTIN: 12000000000012 -> indicator 1, check digit 2 OK"},
  {"ai":"10","title":"BATCH/LOT","value":"LOT-1","text":"(10) BATCH/LOT: LOT-1"}],"errors":[]}
```

The real output is on one line; it is wrapped here to fit. The unit test
`report::tests::json_for_a_valid_line` checks this exact text. `line` is the file line number for
`validate` and the argument number for `parse`. `errors` lists the parse error and the rule problems.

## Batch validation

`gs1 validate <file>` checks each line of a text file. Blank lines and lines that start with `#`
are skipped. Each data line gets a status line with its file line number, then any `ERROR:`
or `RULE:` lines. A summary line comes last. Exit code 0 means every line is valid, 1 means at
least one line is invalid, and 2 means the file cannot be read or has no data lines.

## Sample output

Real output of `cargo run --quiet -- demo` from the GitHub Actions run (Linux).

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

-- Association rules (parse --rules) --
Input: (00)002000000000000011(02)12000000000012(37)24(3301)012345
  (00) SSCC: 002000000000000011 -> extension 0, check digit 1 OK
  (02) CONTENT: 12000000000012 -> indicator 1, check digit 2 OK
  (37) COUNT: 24 -> 24 units
  (3301) GROSS WEIGHT (kg): 012345 -> 1234.5 kg
Input: (01)12000000000012(37)24
  (01) GTIN: 12000000000012 -> indicator 1, check digit 2 OK
  (37) COUNT: 24 -> 24 units
  RULE: AI (37) COUNT requires AI (02)

-- GS1 Digital Link (same data) --
URI:  https://id.example.com/01/12000000000012/10/DEMO-LOT-1001/21/DEMO-SN-0042?17=271130
Back: (01)12000000000012(10)DEMO-LOT-1001(21)DEMO-SN-0042(17)271130

-- GS1-128 barcode (Code 128 symbol values, same data) --
Symbols: 105 102 1 12 0 0 0 0 0 12 10 100 36 37 45 47 13 44 47 52 13 99 10 1 102 17 27 11 30 21 100 36 37 45 47 13 51 46 13 99 0 42 90 106
Modules: 486

-- Batch validation (samples/batch.txt) --
line   6  OK       (00)002000000000000011(02)12000000000012(37)24(3301)012345(400)DEMO-PO-1001(410)0200000000011(420)90210
line   9  OK       (01)12000000000012(13)261015(17)271130(10)DEMO-LOT-1001(3202)002750
line  12  OK       ]C101120000000000292001241DEMO-CP-77<GS>21DEMO-SN-0001
line  15  INVALID  (00)002000000000000028(02)12000000000012
          RULE: AI (02) CONTENT requires AI (37)
line  16  INVALID  (01)12000000000012(37)24
          RULE: AI (37) COUNT requires AI (02)
line  17  INVALID  (414)0200000000012
          ERROR: AI (414) LOC No.: '0200000000012' has a wrong check digit; expected 1
line  18  INVALID  (01)12000000000012(02)12000000000029(37)6
          RULE: AI (01) and AI (02) must not be used together
Summary: 7 lines, 3 valid, 4 invalid
```

GS1-128 barcode written by the Linux CI job with
`gs1 barcode --ref-year 2026 --out ci-out/sample-gs1-128.svg 01=12000000000012 17=271130 10=DEMO-LOT-1001 21=DEMO-SN-0042`
(synthetic data):

![GS1-128 barcode for (01)12000000000012(17)271130(10)DEMO-LOT-1001(21)DEMO-SN-0042](docs/sample-gs1-128.svg)

The Linux CI job also prints `parse --json` and `validate --json` output for the sample data
and uploads all of it as the `samples` artifact.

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
- **Rules.** `src/rules.rs` holds two small tables (requires-any-of, invalid pairs). A rule
  matches an AI by code prefix, so `31` covers 3100-3105.
- **Code 128.** `src/code128.rs` holds the 107 bar/space patterns. A unit test checks that each
  pattern has 11 modules (stop: 13), an even bar count, and no duplicate. The table was also
  compared with an independent open-source table, and the test vectors were decoded back with
  an independent decoder script.
- **JSON.** Written by hand in `src/json.rs` and `src/report.rs` (escape + format), so there is
  still no crate dependency.
- **Layout.** `src/lib.rs` (library), `src/main.rs` (CLI), unit tests next to the code,
  CLI tests in `tests/cli.rs`, sample data in `samples/labels.txt` and `samples/batch.txt`.

## Supported application identifiers

| AI | Data title | Format |
|---|---|---|
| 00 | SSCC | N18 with check digit |
| 01 | GTIN | N14 with check digit |
| 02 | CONTENT | N14 with check digit |
| 10 | BATCH/LOT | X..20, FNC1 |
| 11 | PROD DATE | N6 YYMMDD |
| 13 | PACK DATE | N6 YYMMDD |
| 15 | BEST BEFORE or BEST BY | N6 YYMMDD |
| 17 | USE BY OR EXPIRY | N6 YYMMDD |
| 20 | VARIANT | N2 |
| 21 | SERIAL | X..20, FNC1 |
| 240 | ADDITIONAL ID | X..30, FNC1 |
| 241 | CUST. PART No. | X..30, FNC1 |
| 37 | COUNT | N..8, FNC1 |
| 400 | ORDER NUMBER | X..30, FNC1 |
| 410 | SHIP TO LOC | N13 GLN with check digit |
| 411 | BILL TO | N13 GLN with check digit |
| 412 | PURCHASE FROM | N13 GLN with check digit |
| 413 | SHIP FOR LOC | N13 GLN with check digit |
| 414 | LOC No. | N13 GLN with check digit |
| 420 | SHIP TO POST | X..20, FNC1 |
| 3100-3105 | NET WEIGHT (kg) | N6, last AI digit = decimal places |
| 3200-3205 | NET WEIGHT (lb) | N6, last AI digit = decimal places |
| 3300-3305 | GROSS WEIGHT (kg) | N6, last AI digit = decimal places |
| 30 | VAR. COUNT | N..8, FNC1 |
| 3400-3405 | GROSS WEIGHT (lb) | N6, last AI digit = decimal places |
| 7003 | EXPIRY TIME | N10 YYMMDDhhmm (day 01-31, hour 00-23, minute 00-59), FNC1 |
| 91-98 | INTERNAL | X..90, FNC1 |

## Limits

- The code is compiled and tested only in GitHub Actions (`.github/workflows/ci.yml`, Linux and
  Windows, stable Rust). The last run passed 67 unit tests and 28 CLI tests on both. The
  check-digit, date and Code 128 test vectors were cross-checked with an independent script.
- Only the AIs in the table above. Other AIs are rejected as "unknown or unsupported". AI 99
  (internal) is not supported, so that old behavior and tests stay the same.
- `decode-symbols` reads symbol values, not images. It does not decode code set A or the
  function characters FNC2, FNC3, FNC4 and SHIFT.
- The SVG encoder does not pick the shortest symbol (no code set A, no shift character); the
  output is valid Code 128 but can be a few symbols longer than needed.
- The association rules are a subset of the GS1 rules. Rules that name unsupported AIs
  (for example 8006 or 8026) are not checked.
- Digital Link: uncompressed URIs only; primary keys 01, 00 and 414 only; qualifier 22 and
  254 are not supported. A `+` in a value is read as `+`, not as a space.
- `sscc` accepts a company prefix of 4 to 12 digits; it does not check prefix ownership.

## Data

All data in this repository is synthetic. The sample keys use the GS1 restricted-circulation
number ranges (prefix 02x / 2xx), which are not assigned to any company. Lot and serial values
such as `DEMO-LOT-1001` are invented. `id.example.com` is a reserved example domain.

## License

MIT. See `LICENSE`.
