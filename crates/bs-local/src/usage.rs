//! Lightweight token, cache, and USD usage aggregator for AI session logs.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Token, cache, and estimated cost record for a single AI session or turn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionUsage {
    /// Provider name (e.g. `"anthropic"`, `"openai"`, `"gemini"`, `"local"`).
    pub provider: String,
    /// Model identifier (e.g. `"claude-sonnet-4"`, `"gpt-4o"`).
    pub model: String,
    /// Uncached input/prompt tokens.
    pub input_tokens: u64,
    /// Output/completion tokens.
    pub output_tokens: u64,
    /// Tokens served from prompt cache.
    pub cache_read_tokens: u64,
    /// Tokens written into prompt cache.
    pub cache_write_tokens: u64,
    /// Estimated cost in USD for this record.
    pub estimated_usd: f64,
}

impl SessionUsage {
    /// Total tokens across input, output, cache reads, and cache writes.
    #[must_use]
    pub const fn total_tokens(&self) -> u64 {
        self.input_tokens
            .saturating_add(self.output_tokens)
            .saturating_add(self.cache_read_tokens)
            .saturating_add(self.cache_write_tokens)
    }

    /// Accumulate another record's counters into `self`.
    pub fn add_assign(&mut self, other: &Self) {
        self.input_tokens = self.input_tokens.saturating_add(other.input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(other.output_tokens);
        self.cache_read_tokens = self
            .cache_read_tokens
            .saturating_add(other.cache_read_tokens);
        self.cache_write_tokens = self
            .cache_write_tokens
            .saturating_add(other.cache_write_tokens);
        self.estimated_usd += other.estimated_usd;
    }
}

/// Aggregated token, cache, and cost metrics across multiple [`SessionUsage`] records.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct UsageTotals {
    /// Number of aggregated session records.
    pub session_count: usize,
    /// Sum of uncached input tokens.
    pub input_tokens: u64,
    /// Sum of output tokens.
    pub output_tokens: u64,
    /// Sum of cache read tokens.
    pub cache_read_tokens: u64,
    /// Sum of cache write tokens.
    pub cache_write_tokens: u64,
    /// Sum of all token categories.
    pub total_tokens: u64,
    /// Ratio of cache read tokens over total prompt-side tokens (`0.0..=1.0`).
    pub cache_hit_ratio: f64,
    /// Total estimated USD cost.
    pub total_usd: f64,
    /// Rollup grouped by provider name.
    pub by_provider: BTreeMap<String, SessionUsage>,
    /// Rollup grouped by model identifier.
    pub by_model: BTreeMap<String, SessionUsage>,
}

/// Aggregate a slice of [`SessionUsage`] entries into global, per-provider, and per-model totals.
#[must_use]
pub fn aggregate_usage(sessions: &[SessionUsage]) -> UsageTotals {
    let mut totals = UsageTotals {
        session_count: sessions.len(),
        ..Default::default()
    };

    for entry in sessions {
        totals.input_tokens = totals.input_tokens.saturating_add(entry.input_tokens);
        totals.output_tokens = totals.output_tokens.saturating_add(entry.output_tokens);
        totals.cache_read_tokens = totals
            .cache_read_tokens
            .saturating_add(entry.cache_read_tokens);
        totals.cache_write_tokens = totals
            .cache_write_tokens
            .saturating_add(entry.cache_write_tokens);
        totals.total_usd += entry.estimated_usd;

        totals
            .by_provider
            .entry(entry.provider.clone())
            .and_modify(|acc| acc.add_assign(entry))
            .or_insert_with(|| entry.clone());

        totals
            .by_model
            .entry(entry.model.clone())
            .and_modify(|acc| acc.add_assign(entry))
            .or_insert_with(|| entry.clone());
    }

    totals.total_tokens = totals
        .input_tokens
        .saturating_add(totals.output_tokens)
        .saturating_add(totals.cache_read_tokens)
        .saturating_add(totals.cache_write_tokens);

    let prompt_side = totals
        .input_tokens
        .saturating_add(totals.cache_read_tokens)
        .saturating_add(totals.cache_write_tokens);
    totals.cache_hit_ratio = if prompt_side == 0 {
        0.0
    } else {
        (totals.cache_read_tokens as f64) / (prompt_side as f64)
    };

    totals
}

/// Parse common AI session JSONL lines into [`SessionUsage`] records, skipping malformed
/// lines or entries without any token/cost fields.
#[must_use]
pub fn parse_session_usage_jsonl(provider: &str, jsonl: &str) -> Vec<SessionUsage> {
    let mut out = Vec::new();
    for line in jsonl.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let usage = value
            .get("usage")
            .or_else(|| value.get("message").and_then(|m| m.get("usage")))
            .unwrap_or(&value);

        let input_tokens = pick_u64(usage, &["input_tokens", "prompt_tokens"]);
        let output_tokens = pick_u64(usage, &["output_tokens", "completion_tokens"]);
        let cache_read_tokens = pick_u64(usage, &["cache_read_input_tokens", "cache_read_tokens"]);
        let cache_write_tokens = pick_u64(
            usage,
            &["cache_creation_input_tokens", "cache_write_tokens"],
        );
        let estimated_usd = pick_f64(&value, &["estimated_usd", "cost_usd", "costUSD"])
            .or_else(|| pick_f64(usage, &["estimated_usd", "cost_usd"]))
            .unwrap_or(0.0);

        if input_tokens == 0
            && output_tokens == 0
            && cache_read_tokens == 0
            && cache_write_tokens == 0
            && estimated_usd == 0.0
        {
            continue;
        }

        let model = value
            .get("model")
            .or_else(|| value.get("message").and_then(|m| m.get("model")))
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string();

        out.push(SessionUsage {
            provider: provider.to_string(),
            model,
            input_tokens,
            output_tokens,
            cache_read_tokens,
            cache_write_tokens,
            estimated_usd,
        });
    }
    out
}

fn pick_u64(obj: &Value, keys: &[&str]) -> u64 {
    for key in keys {
        if let Some(val) = obj.get(*key).and_then(Value::as_u64) {
            return val;
        }
    }
    0
}

fn pick_f64(obj: &Value, keys: &[&str]) -> Option<f64> {
    for key in keys {
        if let Some(val) = obj.get(*key).and_then(Value::as_f64) {
            return Some(val);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregate_usage_sums_tokens_cache_ratio_and_usd_by_provider_and_model() {
        let records = vec![
            SessionUsage {
                provider: "anthropic".to_string(),
                model: "sonnet".to_string(),
                input_tokens: 1_000,
                output_tokens: 500,
                cache_read_tokens: 3_000,
                cache_write_tokens: 0,
                estimated_usd: 0.05,
            },
            SessionUsage {
                provider: "anthropic".to_string(),
                model: "sonnet".to_string(),
                input_tokens: 500,
                output_tokens: 200,
                cache_read_tokens: 500,
                cache_write_tokens: 0,
                estimated_usd: 0.02,
            },
            SessionUsage {
                provider: "openai".to_string(),
                model: "gpt-4o".to_string(),
                input_tokens: 2_000,
                output_tokens: 800,
                cache_read_tokens: 0,
                cache_write_tokens: 0,
                estimated_usd: 0.08,
            },
        ];

        let totals = aggregate_usage(&records);
        assert_eq!(totals.session_count, 3);
        assert_eq!(totals.input_tokens, 3_500);
        assert_eq!(totals.output_tokens, 1_500);
        assert_eq!(totals.cache_read_tokens, 3_500);
        assert_eq!(totals.total_tokens, 8_500);
        assert!((totals.cache_hit_ratio - 0.5).abs() < 1e-6);
        assert!((totals.total_usd - 0.15).abs() < 1e-6);
        assert_eq!(totals.by_provider.len(), 2);
        assert_eq!(totals.by_provider["anthropic"].input_tokens, 1_500);
        assert_eq!(totals.by_model["gpt-4o"].output_tokens, 800);
    }

    #[test]
    fn parse_jsonl_extracts_nested_usage_and_skips_noise() {
        let log = r#"
not json
{"type":"event","message":{"model":"claude-test","usage":{"input_tokens":120,"output_tokens":30,"cache_read_input_tokens":400}},"cost_usd":0.01}
{"type":"ping"}
{"model":"mini","prompt_tokens":50,"completion_tokens":10,"estimated_usd":0.002}
"#;
        let parsed = parse_session_usage_jsonl("anthropic", log);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].model, "claude-test");
        assert_eq!(parsed[0].cache_read_tokens, 400);
        assert_eq!(parsed[1].input_tokens, 50);
    }
}
