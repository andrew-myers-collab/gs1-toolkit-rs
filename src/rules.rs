//! AI association rules: AIs that need another AI, and pairs that must not
//! appear together. The rules are a subset of the GS1 General Specifications
//! (section 4.14). Alternatives that this toolkit does not support (for
//! example AI 8006 or 8026) are not listed.

use crate::element::Element;

/// An AI (matched by code prefix) needs at least one AI from `any_of`.
struct Requires {
    when: &'static str,
    any_of: &'static [&'static str],
}

static REQUIRES: &[Requires] = &[
    Requires { when: "02", any_of: &["37"] },
    Requires { when: "37", any_of: &["02"] },
    Requires { when: "10", any_of: &["01", "02"] },
    Requires { when: "11", any_of: &["01", "02"] },
    Requires { when: "13", any_of: &["01", "02"] },
    Requires { when: "15", any_of: &["01", "02"] },
    Requires { when: "17", any_of: &["01", "02"] },
    Requires { when: "20", any_of: &["01", "02"] },
    Requires { when: "21", any_of: &["01"] },
    Requires { when: "240", any_of: &["01", "02"] },
    Requires { when: "241", any_of: &["01", "02"] },
    // Trade measures (31nn, 32nn) and logistic measures (33nn).
    Requires { when: "31", any_of: &["01", "02"] },
    Requires { when: "32", any_of: &["01", "02"] },
    Requires { when: "33", any_of: &["00", "01", "02"] },
    // Round 1, from the Release 26.0 mandatory associations. AI 7003 also allows
    // AI 03, which this toolkit does not support.
    Requires { when: "30", any_of: &["01", "02"] },
    Requires { when: "34", any_of: &["00", "01"] },
    Requires { when: "7003", any_of: &["01", "02"] },
];

/// Pairs of AIs that must not be used together.
static INVALID_PAIRS: &[(&str, &str)] = &[("01", "02")];

fn has(elements: &[Element], code: &str) -> bool {
    elements.iter().any(|e| e.def.code == code)
}

/// Check the association rules. Return one message per broken rule.
pub fn check(elements: &[Element]) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for (i, e) in elements.iter().enumerate() {
        let code = e.def.code;
        if seen.contains(&code) {
            continue;
        }
        seen.push(code);
        // The same AI twice with different values is not allowed.
        for other in &elements[i + 1..] {
            if other.def.code == code && other.value != e.value {
                problems.push(format!(
                    "AI ({}) {} appears twice with different values",
                    code, e.def.title
                ));
                break;
            }
        }
        for rule in REQUIRES {
            if !code.starts_with(rule.when) {
                continue;
            }
            if rule.any_of.iter().any(|need| has(elements, need)) {
                continue;
            }
            let names: Vec<String> = rule.any_of.iter().map(|n| format!("({})", n)).collect();
            problems.push(format!(
                "AI ({}) {} requires AI {}",
                code,
                e.def.title,
                names.join(" or ")
            ));
        }
    }
    for pair in INVALID_PAIRS {
        if has(elements, pair.0) && has(elements, pair.1) {
            problems.push(format!(
                "AI ({}) and AI ({}) must not be used together",
                pair.0, pair.1
            ));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::parse;

    fn rules_for(input: &str) -> Vec<String> {
        check(&parse(input, 2026).unwrap())
    }

    #[test]
    fn valid_combinations_pass() {
        assert!(rules_for("(00)002000000000000011").is_empty());
        assert!(rules_for("(00)002000000000000011(02)12000000000012(37)24").is_empty());
        assert!(rules_for("(01)12000000000012(17)271130(10)LOT-1(21)SN-1").is_empty());
        assert!(rules_for("(00)002000000000000011(3301)012345(400)PO-1(410)0200000000011").is_empty());
        assert!(rules_for("(01)12000000000012(3202)000500(20)01(240)A-1(241)P-1(13)261015").is_empty());
    }

    #[test]
    fn content_requires_count() {
        let p = rules_for("(00)002000000000000011(02)12000000000012");
        assert_eq!(p, vec!["AI (02) CONTENT requires AI (37)".to_string()]);
    }

    #[test]
    fn count_requires_content() {
        let p = rules_for("(01)12000000000012(37)24");
        assert_eq!(p, vec!["AI (37) COUNT requires AI (02)".to_string()]);
    }

    #[test]
    fn attributes_require_a_trade_item() {
        let p = rules_for("(10)LOT-1(17)271130(3102)001250");
        assert_eq!(
            p,
            vec![
                "AI (10) BATCH/LOT requires AI (01) or (02)".to_string(),
                "AI (17) USE BY OR EXPIRY requires AI (01) or (02)".to_string(),
                "AI (3102) NET WEIGHT (kg) requires AI (01) or (02)".to_string(),
            ]
        );
        let p = rules_for("(02)12000000000012(37)5(21)SN-1");
        assert_eq!(p, vec!["AI (21) SERIAL requires AI (01)".to_string()]);
        let p = rules_for("(3300)000100");
        assert_eq!(p, vec!["AI (3300) GROSS WEIGHT (kg) requires AI (00) or (01) or (02)".to_string()]);
    }

    #[test]
    fn gtin_and_content_together_are_invalid() {
        let p = rules_for("(01)12000000000012(02)12000000000012(37)1");
        assert_eq!(p, vec!["AI (01) and AI (02) must not be used together".to_string()]);
    }

    #[test]
    fn duplicate_ai_with_new_value_is_reported_once() {
        let p = rules_for("(01)12000000000012(10)A(10)B(10)C");
        assert_eq!(p, vec!["AI (10) BATCH/LOT appears twice with different values".to_string()]);
        assert!(rules_for("(01)12000000000012(10)A(10)A").is_empty());
    }

    // ---- Round 1 ----

    #[test]
    fn rules_ai_30_requires_01_or_02() {
        let p = rules_for("(30)12");
        assert_eq!(p, vec!["AI (30) VAR. COUNT requires AI (01) or (02)".to_string()]);
        assert!(rules_for("(01)12000000000012(30)12").is_empty());
        assert!(rules_for("(02)12000000000012(37)1(30)12").is_empty());
    }

    #[test]
    fn rules_ai_34nn_requires_00_or_01() {
        let p = rules_for("(3400)000100");
        assert_eq!(p, vec!["AI (3400) GROSS WEIGHT (lb) requires AI (00) or (01)".to_string()]);
        let p = rules_for("(02)12000000000012(37)24(3405)012345");
        assert_eq!(p, vec!["AI (3405) GROSS WEIGHT (lb) requires AI (00) or (01)".to_string()]);
        assert!(rules_for("(00)002000000000000011(3401)012345").is_empty());
        assert!(rules_for("(01)12000000000012(3402)012345").is_empty());
    }

    #[test]
    fn rules_ai_7003_requires_01_or_02() {
        let p = rules_for("(7003)2611301430");
        assert_eq!(p, vec!["AI (7003) EXPIRY TIME requires AI (01) or (02)".to_string()]);
        assert!(rules_for("(01)12000000000012(7003)2611301430").is_empty());
        assert!(rules_for("(02)12000000000012(37)6(7003)2611301430").is_empty());
    }

    #[test]
    fn rules_round1_valid_combinations_pass() {
        assert!(rules_for(
            "(01)12000000000012(30)24(3402)012345(7003)2611301430(91)DEMO-INT-1(98)X"
        )
        .is_empty());
        // Internal AIs 91-98 have no association rule.
        assert!(rules_for("(91)DEMO-INT-1").is_empty());
        assert!(rules_for("(98)X(95)Y").is_empty());
        // Old rules give the same result as before.
        assert_eq!(
            rules_for("(3300)000100"),
            vec!["AI (3300) GROSS WEIGHT (kg) requires AI (00) or (01) or (02)".to_string()]
        );
    }
}
