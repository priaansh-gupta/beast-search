//! Pure-Rust DataTrove-style text and dataset row quality heuristics.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Threshold configuration for DataTrove-style quality scoring.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QualityConfig {
    /// Minimum acceptable non-empty line length in characters.
    pub min_line_length: usize,
    /// Maximum acceptable non-empty line length in characters.
    pub max_line_length: usize,
    /// Maximum acceptable duplicate-line repetition ratio in `[0.0, 1.0]`.
    pub max_repetition_ratio: f64,
    /// Maximum acceptable punctuation/symbol character density in `[0.0, 1.0]`.
    pub max_symbol_density: f64,
    /// Minimum overall quality score in `[0.0, 1.0]` to pass.
    pub min_score: f64,
}

impl Default for QualityConfig {
    fn default() -> Self {
        Self {
            min_line_length: 10,
            max_line_length: 1000,
            max_repetition_ratio: 0.3,
            max_symbol_density: 0.25,
            min_score: 0.6,
        }
    }
}

/// Quality evaluation metrics for a text sample or set of dataset rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QualityReport {
    /// Fraction of lines that are duplicates of an earlier line (`0.0..=1.0`).
    pub repetition_ratio: f64,
    /// Fraction of non-whitespace characters that are symbols/punctuation (`0.0..=1.0`).
    pub symbol_density: f64,
    /// Shortest non-empty line length in Unicode scalar values.
    pub min_line_length: usize,
    /// Longest non-empty line length in Unicode scalar values.
    pub max_line_length: usize,
    /// Number of non-empty lines inspected.
    pub line_count: usize,
    /// Overall composite quality score in `[0.0, 1.0]`.
    pub score: f64,
    /// Whether the sample satisfies the configured thresholds.
    pub passed: bool,
}

/// Evaluates text using DataTrove-style heuristics (repetition ratio, symbol density,
/// min/max line length, and composite quality score).
#[must_use]
pub fn score_text(text: &str, config: &QualityConfig) -> QualityReport {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    if lines.is_empty() {
        return QualityReport {
            repetition_ratio: 0.0,
            symbol_density: 0.0,
            min_line_length: 0,
            max_line_length: 0,
            line_count: 0,
            score: 0.0,
            passed: false,
        };
    }

    let mut seen = std::collections::HashSet::with_capacity(lines.len());
    let mut duplicates = 0usize;
    let mut min_line_length = usize::MAX;
    let mut max_line_length = 0usize;

    for line in &lines {
        let len = line.chars().count();
        if len < min_line_length {
            min_line_length = len;
        }
        if len > max_line_length {
            max_line_length = len;
        }
        if !seen.insert(*line) {
            duplicates += 1;
        }
    }

    let repetition_ratio = duplicates as f64 / lines.len() as f64;

    let mut non_ws = 0usize;
    let mut symbols = 0usize;
    for ch in text.chars() {
        if ch.is_whitespace() {
            continue;
        }
        non_ws += 1;
        if !ch.is_alphanumeric() {
            symbols += 1;
        }
    }
    let symbol_density = if non_ws == 0 {
        0.0
    } else {
        symbols as f64 / non_ws as f64
    };

    let mut score = 1.0_f64;

    if repetition_ratio > config.max_repetition_ratio {
        score -= (repetition_ratio - config.max_repetition_ratio).min(0.5);
    } else {
        score -= repetition_ratio * 0.2;
    }

    if symbol_density > config.max_symbol_density {
        score -= (symbol_density - config.max_symbol_density).min(0.5);
    }

    if min_line_length < config.min_line_length {
        score -= 0.15;
    }
    if max_line_length > config.max_line_length {
        score -= 0.15;
    }

    let score = score.clamp(0.0, 1.0);
    let passed = score >= config.min_score
        && repetition_ratio <= config.max_repetition_ratio
        && symbol_density <= config.max_symbol_density
        && min_line_length >= config.min_line_length
        && max_line_length <= config.max_line_length;

    QualityReport {
        repetition_ratio,
        symbol_density,
        min_line_length,
        max_line_length,
        line_count: lines.len(),
        score,
        passed,
    }
}

/// Evaluates JSON dataset rows by flattening string leaf values into lines.
#[must_use]
pub fn score_rows(rows: &[Value], config: &QualityConfig) -> QualityReport {
    let mut buf = String::new();
    for row in rows {
        collect_strings(row, &mut buf);
    }
    score_text(&buf, config)
}

fn collect_strings(value: &Value, out: &mut String) {
    match value {
        Value::String(s) => {
            if !s.trim().is_empty() {
                out.push_str(s);
                out.push('\n');
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_strings(item, out);
            }
        }
        Value::Object(map) => {
            for v in map.values() {
                collect_strings(v, out);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn clean_text_passes_with_high_score() {
        let text = "The quick brown fox jumps over the lazy dog.\n\
                    Open research datasets accelerate reproducible science.\n\
                    Quality filtering removes noisy boilerplate lines.";
        let report = score_text(text, &QualityConfig::default());
        assert!(report.passed);
        assert_eq!(report.line_count, 3);
        assert_eq!(report.repetition_ratio, 0.0);
        assert!(report.score >= 0.9);
    }

    #[test]
    fn high_repetition_fails() {
        let text = "Duplicate boilerplate line here\n\
                    Duplicate boilerplate line here\n\
                    Duplicate boilerplate line here\n\
                    Duplicate boilerplate line here";
        let report = score_text(text, &QualityConfig::default());
        assert!(!report.passed);
        assert!(report.repetition_ratio >= 0.7);
        assert!(report.score < 0.7);
    }

    #[test]
    fn high_symbol_density_fails() {
        let text = "!!!@@@###$$$%%%^^^&&&***((()))\n###$$$%%%^^^&&&***((()))___+++";
        let report = score_text(text, &QualityConfig::default());
        assert!(!report.passed);
        assert!(report.symbol_density > 0.9);
    }

    #[test]
    fn short_line_reduces_score() {
        let text = "hi\nThis is a normal sentence with enough length.";
        let report = score_text(text, &QualityConfig::default());
        assert_eq!(report.min_line_length, 2);
        assert!(!report.passed);
    }

    #[test]
    fn empty_text_returns_zero_report() {
        let report = score_text("   \n\n  ", &QualityConfig::default());
        assert!(!report.passed);
        assert_eq!(report.line_count, 0);
        assert_eq!(report.score, 0.0);
    }

    #[test]
    fn scores_json_rows() {
        let rows = vec![
            json!({"row": {"text": "First informative sentence about climate data."}}),
            json!({"row": {"text": "Second informative sentence about ocean temperatures."}}),
        ];
        let report = score_rows(&rows, &QualityConfig::default());
        assert!(report.passed);
        assert_eq!(report.line_count, 2);
    }
}
