#![forbid(unsafe_code)]
//! Curated zero-key and free-tier LLM API entries inspired by `awesome-free-llm-apis`.
//!
//! Entries clearly distinguish strictly keyless endpoints (`zero_key: true`) from
//! OpenAI-compatible gateways offering a free tier that may require a free API key.

use serde::Serialize;

/// Attribution for the curated free LLM API list.
pub const AWESOME_FREE_LLM_APIS_URL: &str = "https://github.com/cheahjs/free-llm-api-resources";

/// Curated LLM API provider or gateway entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FreeLlmProvider {
    /// Stable lowercase slug identifier.
    pub id: &'static str,
    /// Human-readable provider or gateway name.
    pub name: &'static str,
    /// Base API endpoint URL.
    pub base_url: &'static str,
    /// Whether the endpoint exposes an OpenAI-compatible `/chat/completions` schema.
    pub openai_compatible: bool,
    /// True when no API key is required for basic access; false for free-tier key signup.
    pub zero_key: bool,
    /// Concise note describing auth expectations.
    pub auth_note: &'static str,
    /// Summary of advertised free limits or quotas (verify live terms before use).
    pub free_tier_limits: &'static str,
    /// Documentation or signup URL.
    pub docs_url: &'static str,
    /// Searchable tags.
    pub tags: &'static [&'static str],
}

/// Curated zero-key and free-tier OpenAI-compatible LLM API providers.
pub const CURATED_FREE_LLM_APIS: &[FreeLlmProvider] = &[
    FreeLlmProvider {
        id: "pollinations",
        name: "Pollinations AI",
        base_url: "https://text.pollinations.ai/openai",
        openai_compatible: true,
        zero_key: true,
        auth_note: "No API key required (public rate-limited gateway)",
        free_tier_limits: "Rate-limited public access; verify current fair-use limits",
        docs_url: "https://github.com/pollinations/pollinations",
        tags: &["zero-key", "openai-compatible", "gateway", "text"],
    },
    FreeLlmProvider {
        id: "llm7",
        name: "LLM7.io",
        base_url: "https://api.llm7.io/v1",
        openai_compatible: true,
        zero_key: true,
        auth_note: "No API key required for anonymous tier (optional token for higher limits)",
        free_tier_limits: "Anonymous rate-limited tier; optional free token increases quota",
        docs_url: "https://llm7.io/",
        tags: &["zero-key", "openai-compatible", "gateway"],
    },
    FreeLlmProvider {
        id: "g4f-local",
        name: "OpenAI-Compatible Local (Ollama)",
        base_url: "http://127.0.0.1:11434/v1",
        openai_compatible: true,
        zero_key: true,
        auth_note: "No API key required (self-hosted local runtime)",
        free_tier_limits: "Unlimited local inference bounded by host hardware",
        docs_url: "https://ollama.com/",
        tags: &["zero-key", "openai-compatible", "local", "self-hosted"],
    },
    FreeLlmProvider {
        id: "openrouter-free",
        name: "OpenRouter (:free models)",
        base_url: "https://openrouter.ai/api/v1",
        openai_compatible: true,
        zero_key: false,
        auth_note: "Free API key required (`OPENROUTER_API_KEY`); no card for `:free` models",
        free_tier_limits: "Daily request caps on `:free` suffixed models",
        docs_url: "https://openrouter.ai/docs/quickstart",
        tags: &["free-tier", "openai-compatible", "gateway", "multi-model"],
    },
    FreeLlmProvider {
        id: "groq-free",
        name: "Groq Cloud",
        base_url: "https://api.groq.com/openai/v1",
        openai_compatible: true,
        zero_key: false,
        auth_note: "Free API key required (`GROQ_API_KEY`); no credit card required",
        free_tier_limits: "Free developer tier with RPM/TPM/RPD quotas per model",
        docs_url: "https://console.groq.com/docs/openai",
        tags: &["free-tier", "openai-compatible", "fast", "llama"],
    },
    FreeLlmProvider {
        id: "google-ai-studio",
        name: "Google AI Studio (Gemini)",
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        openai_compatible: true,
        zero_key: false,
        auth_note: "Free API key required (`GEMINI_API_KEY`); no billing required for free tier",
        free_tier_limits: "Free tier RPM/RPD quotas on Flash/Lite models",
        docs_url: "https://ai.google.dev/gemini-api/docs/openai",
        tags: &["free-tier", "openai-compatible", "gemini", "multimodal"],
    },
    FreeLlmProvider {
        id: "github-models",
        name: "GitHub Models",
        base_url: "https://models.inference.ai.azure.com",
        openai_compatible: true,
        zero_key: false,
        auth_note: "GitHub PAT required (free with GitHub account)",
        free_tier_limits: "Free prototyping rate limits tied to GitHub account tier",
        docs_url: "https://docs.github.com/en/github-models",
        tags: &["free-tier", "openai-compatible", "github"],
    },
    FreeLlmProvider {
        id: "cerebras-free",
        name: "Cerebras Inference",
        base_url: "https://api.cerebras.ai/v1",
        openai_compatible: true,
        zero_key: false,
        auth_note: "Free API key required (`CEREBRAS_API_KEY`)",
        free_tier_limits: "Free developer tier with daily token/request caps",
        docs_url: "https://inference-docs.cerebras.ai/",
        tags: &["free-tier", "openai-compatible", "fast"],
    },
    FreeLlmProvider {
        id: "cloudflare-workers-ai",
        name: "Cloudflare Workers AI",
        base_url: "https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/v1",
        openai_compatible: true,
        zero_key: false,
        auth_note: "Cloudflare account + API token required (free Workers tier)",
        free_tier_limits: "Daily free neuron allocation across open-weight models",
        docs_url: "https://developers.cloudflare.com/workers-ai/",
        tags: &["free-tier", "openai-compatible", "edge", "cloudflare"],
    },
];

/// Returns all curated zero-key and free-tier LLM API providers.
#[must_use]
#[optimize(size)]
pub const fn curated_free_llm_apis() -> &'static [FreeLlmProvider] {
    CURATED_FREE_LLM_APIS
}

/// Filters curated LLM API entries by optional query string and `zero_key_only` flag.
#[must_use]
#[optimize(size)]
pub fn filter_free_llm_apis(
    query: Option<&str>,
    zero_key_only: bool,
) -> Vec<&'static FreeLlmProvider> {
    let needle = query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    CURATED_FREE_LLM_APIS
        .iter()
        .filter(|p| {
            if zero_key_only && !p.zero_key {
                return false;
            }
            if let Some(ref q) = needle {
                let hay = format!(
                    "{} {} {} {} {}",
                    p.id,
                    p.name,
                    p.auth_note,
                    p.free_tier_limits,
                    p.tags.join(" ")
                )
                .to_ascii_lowercase();
                if !hay.contains(q.as_str()) {
                    return false;
                }
            }
            true
        })
        .collect()
}

/// Parsed provider record matching the CC0-1.0 `awesome-free-llm-apis` `data.json` schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AwesomeFreeLlmRecord {
    /// Provider display name.
    pub name: String,
    /// Upstream category (e.g. `provider_api`).
    pub category: String,
    /// Optional base endpoint URL (`baseUrl`).
    pub base_url: Option<String>,
    /// Provider documentation / signup URL.
    pub url: String,
    /// Summary of free-tier terms.
    pub description: String,
    /// Number of listed free models.
    pub model_count: usize,
}

/// Parses a JSON payload following the `awesome-free-llm-apis` `data.json` schema.
///
/// Bounded to `limit` records (minimum 1) and skips entries missing required string fields.
#[must_use]
#[optimize(size)]
pub fn parse_awesome_free_llm_json(
    value: &serde_json::Value,
    limit: usize,
) -> Vec<AwesomeFreeLlmRecord> {
    let Some(providers) = value.get("providers").and_then(serde_json::Value::as_array) else {
        return Vec::new();
    };
    let cap = limit.max(1);
    providers
        .iter()
        .take(cap)
        .filter_map(|item| {
            let name = item.get("name").and_then(serde_json::Value::as_str)?.trim();
            let url = item.get("url").and_then(serde_json::Value::as_str)?.trim();
            if name.is_empty() || !url.starts_with("https://") {
                return None;
            }
            let category = item
                .get("category")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("provider_api")
                .to_string();
            let base_url = item
                .get("baseUrl")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| s.starts_with("https://"))
                .map(str::to_string);
            let description = item
                .get("description")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_string();
            let model_count = item
                .get("models")
                .and_then(serde_json::Value::as_array)
                .map_or(0, Vec::len);
            Some(AwesomeFreeLlmRecord {
                name: name.to_string(),
                category,
                base_url,
                url: url.to_string(),
                description,
                model_count,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn curated_free_llm_apis_have_unique_ids_and_valid_urls() {
        let all = curated_free_llm_apis();
        assert!(all.len() >= 8);
        let mut seen = HashSet::new();
        for p in all {
            assert!(seen.insert(p.id), "duplicate id: {}", p.id);
            assert!(p.docs_url.starts_with("https://"));
            assert!(
                p.base_url.starts_with("https://") || p.base_url.starts_with("http://127.0.0.1")
            );
            assert!(p.openai_compatible);
        }
    }

    #[test]
    fn filters_strictly_zero_key_and_by_query() {
        let keyless = filter_free_llm_apis(None, true);
        assert!(keyless.len() >= 2);
        assert!(keyless.iter().all(|p| p.zero_key));
        assert!(keyless.iter().any(|p| p.id == "pollinations"));
        assert!(!keyless.iter().any(|p| p.id == "openrouter-free"));

        let groq = filter_free_llm_apis(Some("groq"), false);
        assert_eq!(groq.len(), 1);
        assert_eq!(groq[0].id, "groq-free");
    }

    #[test]
    fn parses_awesome_free_llm_data_json_and_filters_invalid_urls() {
        let payload = serde_json::json!({
            "lastUpdated": "2026-11-15",
            "providers": [
                {
                    "name": "Example LLM",
                    "category": "provider_api",
                    "url": "https://example.com/keys",
                    "baseUrl": "https://api.example.com/v1",
                    "description": "Free tier",
                    "models": [{ "id": "m1" }, { "id": "m2" }]
                },
                {
                    "name": "Insecure Provider",
                    "url": "http://insecure.example.com/keys"
                }
            ]
        });
        let records = parse_awesome_free_llm_json(&payload, 10);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].name, "Example LLM");
        assert_eq!(
            records[0].base_url.as_deref(),
            Some("https://api.example.com/v1")
        );
        assert_eq!(records[0].model_count, 2);
    }
}
