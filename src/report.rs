//! Check results for one input or a whole file, as text or JSON.

use crate::element::{self, Element};
use crate::json;
use crate::rules;

/// The result of checking one input.
#[derive(Clone, Debug)]
pub struct LineResult {
    /// File line number (batch) or argument number (parse), from 1.
    pub line: usize,
    pub input: String,
    pub elements: Vec<Element>,
    /// The parse or value error, if any. Then `elements` is empty.
    pub error: Option<String>,
    /// Broken association rules (only when rules are on).
    pub rule_errors: Vec<String>,
}

impl LineResult {
    pub fn is_valid(&self) -> bool {
        self.error.is_none() && self.rule_errors.is_empty()
    }

    /// All errors: the parse error first, then the rule errors.
    pub fn all_errors(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(e) = &self.error {
            out.push(e.clone());
        }
        for r in &self.rule_errors {
            out.push(r.clone());
        }
        out
    }

    /// One JSON object for this result.
    pub fn to_json(&self, ref_year: u32) -> String {
        let parts: Vec<String> = self
            .elements
            .iter()
            .map(|e| element_json(e, ref_year))
            .collect();
        format!(
            "{{\"line\":{},\"input\":{},\"valid\":{},\"elements\":[{}],\"errors\":{}}}",
            self.line,
            json::quote(&self.input),
            self.is_valid(),
            parts.join(","),
            json::string_array(&self.all_errors())
        )
    }
}

/// One JSON object for an element: AI, title, value and the description line.
pub fn element_json(e: &Element, ref_year: u32) -> String {
    format!(
        "{{\"ai\":{},\"title\":{},\"value\":{},\"text\":{}}}",
        json::quote(e.def.code),
        json::quote(e.def.title),
        json::quote(&e.value),
        json::quote(&element::describe(e, ref_year))
    )
}

/// Build a result from a parse outcome, and check the rules when asked.
pub fn from_parsed(
    line: usize,
    input: &str,
    parsed: Result<Vec<Element>, String>,
    check_rules: bool,
) -> LineResult {
    match parsed {
        Ok(elements) => {
            let rule_errors = if check_rules {
                rules::check(&elements)
            } else {
                Vec::new()
            };
            LineResult {
                line,
                input: input.to_string(),
                elements,
                error: None,
                rule_errors,
            }
        }
        Err(e) => LineResult {
            line,
            input: input.to_string(),
            elements: Vec::new(),
            error: Some(e),
            rule_errors: Vec::new(),
        },
    }
}

/// Parse one element string and check it.
pub fn check_input(line: usize, input: &str, ref_year: u32, check_rules: bool) -> LineResult {
    from_parsed(line, input, element::parse(input, ref_year), check_rules)
}

/// Check each data line of a text. Blank lines and lines that start with '#' are skipped.
pub fn check_text(text: &str, ref_year: u32, check_rules: bool) -> Vec<LineResult> {
    let mut out = Vec::new();
    for (i, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        out.push(check_input(i + 1, line, ref_year, check_rules));
    }
    out
}

/// Counts for a batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub lines: usize,
    pub valid: usize,
    pub invalid: usize,
}

pub fn summarize(results: &[LineResult]) -> Summary {
    let valid = results.iter().filter(|r| r.is_valid()).count();
    Summary {
        lines: results.len(),
        valid,
        invalid: results.len() - valid,
    }
}

/// Text output for a batch: one status line per data line, error lines, then the summary.
pub fn batch_text(results: &[LineResult]) -> String {
    let mut out = String::new();
    for r in results {
        let status = if r.is_valid() { "OK" } else { "INVALID" };
        out.push_str(&format!(
            "line {:>3}  {:<7}  {}\n",
            r.line,
            status,
            element::show_gs(&r.input)
        ));
        if let Some(e) = &r.error {
            out.push_str(&format!("          ERROR: {}\n", e));
        }
        for e in &r.rule_errors {
            out.push_str(&format!("          RULE: {}\n", e));
        }
    }
    let s = summarize(results);
    out.push_str(&format!(
        "Summary: {} lines, {} valid, {} invalid\n",
        s.lines, s.valid, s.invalid
    ));
    out
}

/// JSON output for a batch: file name, summary and every result.
pub fn batch_json(file: &str, results: &[LineResult], ref_year: u32) -> String {
    let s = summarize(results);
    let parts: Vec<String> = results.iter().map(|r| r.to_json(ref_year)).collect();
    format!(
        "{{\"file\":{},\"summary\":{{\"lines\":{},\"valid\":{},\"invalid\":{}}},\"results\":[{}]}}",
        json::quote(file),
        s.lines,
        s.valid,
        s.invalid,
        parts.join(",")
    )
}

/// Quote one CSV field when it holds a comma, a quote or a line break.
/// A quote inside a quoted field is doubled.
pub fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// CSV output for a batch: a header, then one row per data line.
/// Columns: line, status (OK or INVALID), ai_count, errors (joined with "; ").
pub fn batch_csv(results: &[LineResult]) -> String {
    let mut out = String::from("line,status,ai_count,errors\n");
    for r in results {
        let status = if r.is_valid() { "OK" } else { "INVALID" };
        out.push_str(&format!(
            "{},{},{},{}\n",
            r.line,
            status,
            r.elements.len(),
            csv_field(&r.all_errors().join("; "))
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const Y: u32 = 2026;

    #[test]
    fn json_for_a_valid_line() {
        let r = check_input(1, "(01)12000000000012(10)LOT-1", Y, true);
        assert!(r.is_valid());
        assert_eq!(
            r.to_json(Y),
            "{\"line\":1,\"input\":\"(01)12000000000012(10)LOT-1\",\"valid\":true,\"elements\":[\
             {\"ai\":\"01\",\"title\":\"GTIN\",\"value\":\"12000000000012\",\
             \"text\":\"(01) GTIN: 12000000000012 -> indicator 1, check digit 2 OK\"},\
             {\"ai\":\"10\",\"title\":\"BATCH/LOT\",\"value\":\"LOT-1\",\"text\":\"(10) BATCH/LOT: LOT-1\"}],\
             \"errors\":[]}"
        );
    }

    #[test]
    fn json_for_errors() {
        let r = check_input(4, "(01)12000000000013", Y, true);
        assert!(!r.is_valid());
        let j = r.to_json(Y);
        assert!(j.starts_with("{\"line\":4,"), "{}", j);
        assert!(j.contains("\"valid\":false"), "{}", j);
        assert!(j.contains("\"elements\":[]"), "{}", j);
        assert!(j.contains("expected 2"), "{}", j);

        let r = check_input(5, "(01)12000000000012(37)24", Y, true);
        assert!(!r.is_valid());
        assert!(r.to_json(Y).ends_with("\"errors\":[\"AI (37) COUNT requires AI (02)\"]}"));
    }

    #[test]
    fn rules_off_keeps_old_behavior() {
        let r = check_input(1, "(01)12000000000012(37)24", Y, false);
        assert!(r.is_valid());
    }

    #[test]
    fn batch_counts_and_line_numbers() {
        let text = "# comment\n\n(00)002000000000000011\r\n(01)12000000000013\n(01)12000000000012(37)24\n";
        let results = check_text(text, Y, true);
        let lines: Vec<usize> = results.iter().map(|r| r.line).collect();
        assert_eq!(lines, vec![3, 4, 5]);
        assert_eq!(summarize(&results), Summary { lines: 3, valid: 1, invalid: 2 });
        let t = batch_text(&results);
        assert!(t.contains("line   3  OK       (00)002000000000000011\n"), "{}", t);
        assert!(t.contains("line   4  INVALID  (01)12000000000013\n"), "{}", t);
        assert!(t.contains("          RULE: AI (37) COUNT requires AI (02)\n"), "{}", t);
        assert!(t.ends_with("Summary: 3 lines, 1 valid, 2 invalid\n"), "{}", t);
        let j = batch_json("x.txt", &results, Y);
        assert!(j.starts_with(
            "{\"file\":\"x.txt\",\"summary\":{\"lines\":3,\"valid\":1,\"invalid\":2},\"results\":[{\"line\":3,"
        ), "{}", j);
        assert!(j.ends_with("]}"), "{}", j);
    }

    // ---- Round 2: CSV ----

    #[test]
    fn report_csv_header_and_valid_row() {
        let results = check_text("# c\n(01)12000000000012(10)LOT-1\n", Y, true);
        assert_eq!(batch_csv(&results), "line,status,ai_count,errors\n2,OK,2,\n");
        assert_eq!(batch_csv(&[]), "line,status,ai_count,errors\n");
    }

    #[test]
    fn report_csv_quoting() {
        assert_eq!(csv_field("plain"), "plain");
        assert_eq!(csv_field(""), "");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
        // A comma in a value that is too long shows up in the error text.
        let line = format!("(10)A,{}", "B".repeat(20));
        let results = check_text(&line, Y, false);
        assert_eq!(
            batch_csv(&results),
            format!(
                "line,status,ai_count,errors\n1,INVALID,0,\"AI (10) BATCH/LOT: value 'A,{}' has 22 characters; it must have 1 to 20\"\n",
                "B".repeat(20)
            )
        );
    }

    #[test]
    fn report_csv_invalid_row() {
        let text = "(00)002000000000000011\n(10)LOT-1(17)271130\n(01)12000000000013\n";
        let csv = batch_csv(&check_text(text, Y, true));
        assert_eq!(
            csv,
            "line,status,ai_count,errors\n\
             1,OK,1,\n\
             2,INVALID,2,AI (10) BATCH/LOT requires AI (01) or (02); AI (17) USE BY OR EXPIRY requires AI (01) or (02)\n\
             3,INVALID,0,AI (01) GTIN: '12000000000013' has a wrong check digit; expected 2\n"
        );
    }
}
