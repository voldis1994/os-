//! NX-PATTERN — minimal command/question frames (§11). Schemas are tools, not Q&A tables.

#![cfg(feature = "std")]

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    Help,
    Status,
    HwReport,
    LearnTypeOf { subject: String, object: String },
    AskTypeOf { subject: String, object: String },
    MemoryStats,
    GoalAdd { text: String },
    Unknown(String),
}

/// Parse a console line into a semantic frame. No hardcoded answers — only structure.
pub fn parse_line(line: &str) -> Frame {
    let t = line.trim();
    if t.is_empty() {
        return Frame::Unknown(String::new());
    }
    let lower = t.to_lowercase();
    if lower == "help" || lower == "!help" {
        return Frame::Help;
    }
    if lower == "status" || lower == "!version" {
        return Frame::Status;
    }
    if lower == "hw report" || lower == "!cpu" || lower == "cpu" {
        return Frame::HwReport;
    }
    if lower == "memory stats" || lower == "!memory" {
        return Frame::MemoryStats;
    }
    if let Some(rest) = lower.strip_prefix("goal add ") {
        return Frame::GoalAdd {
            text: rest.trim().to_string(),
        };
    }
    // !learn X is a type of Y
    if let Some(rest) = strip_cmd(&lower, &["!learn ", "learn "]) {
        if let Some((s, o)) = split_type_of(rest) {
            return Frame::LearnTypeOf {
                subject: s,
                object: o,
            };
        }
    }
    // Is X a type of Y?
    if lower.starts_with("is ") && lower.contains(" type of ") {
        let body = lower.trim_start_matches("is ").trim_end_matches('?');
        if let Some((s, o)) = split_type_of(body) {
            return Frame::AskTypeOf {
                subject: s,
                object: o,
            };
        }
    }
    Frame::Unknown(t.to_string())
}

fn strip_cmd<'a>(s: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    for p in prefixes {
        if let Some(r) = s.strip_prefix(p) {
            return Some(r);
        }
    }
    None
}

fn split_type_of(s: &str) -> Option<(String, String)> {
    for sep in [" is a type of ", " a type of ", " type of ", " ir veids "] {
        if let Some((a, b)) = s.split_once(sep) {
            let a = a.trim().to_string();
            let b = b.trim().trim_end_matches('?').to_string();
            if !a.is_empty() && !b.is_empty() {
                return Some((a, b));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_learn_and_ask() {
        assert_eq!(
            parse_line("!learn oak is a type of tree"),
            Frame::LearnTypeOf {
                subject: "oak".into(),
                object: "tree".into()
            }
        );
        assert_eq!(
            parse_line("Is oak a type of tree?"),
            Frame::AskTypeOf {
                subject: "oak".into(),
                object: "tree".into()
            }
        );
    }
}
