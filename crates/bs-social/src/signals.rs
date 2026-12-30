#![forbid(unsafe_code)]
//! Zero-LLM social signal helpers: 2-week event clustering with exponential
//! hotness decay, lexicon sentiment scoring, and buyer-stage tagging.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

/// Default clustering horizon: 14 days (2 weeks) in seconds.
pub const TWO_WEEKS_SECS: u64 = 14 * 86_400;

/// Single social post, thread, or news item input to event clustering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocialEvent {
    /// Stable identifier (URL, post ID, or synthetic key).
    pub id: String,
    /// Headline or post title.
    pub title: String,
    /// Optional body text / snippet.
    pub text: String,
    /// Unix timestamp in seconds.
    pub timestamp_secs: u64,
    /// Engagement metric (points, likes, upvotes, or comments).
    pub engagement: u64,
}

/// Clustered group of related events within a 2-week window with decayed hotness score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventCluster {
    /// Cluster identifier derived from its highest-engagement representative event.
    pub id: String,
    /// Headline of the representative event.
    pub representative_title: String,
    /// Events assigned to this cluster (newest first).
    pub members: Vec<SocialEvent>,
    /// Earliest timestamp in the cluster (Unix seconds).
    pub window_start_secs: u64,
    /// Latest timestamp in the cluster (Unix seconds).
    pub window_end_secs: u64,
    /// Exponentially decayed engagement score summed over members.
    pub hotness_score: f64,
    /// Top shared keywords representing the cluster topic.
    pub keywords: Vec<String>,
}

/// Buyer-intent funnel stage inferred deterministically from text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuyerStage {
    /// User describes a pain point or problem.
    Problem,
    /// User is actively comparing options or alternatives.
    Comparing,
    /// User is migrating away from an existing tool/vendor.
    Switching,
    /// User expresses active purchase/adoption readiness.
    Buying,
    /// No clear buyer-intent signal detected.
    Neutral,
}

impl BuyerStage {
    /// Canonical lowercase label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Problem => "problem",
            Self::Comparing => "comparing",
            Self::Switching => "switching",
            Self::Buying => "buying",
            Self::Neutral => "neutral",
        }
    }
}

/// Cluster events occurring within `now_secs - TWO_WEEKS_SECS..=now_secs` by lexical overlap
/// and score each cluster using exponential hotness decay.
#[must_use]
pub fn cluster_events_with_decay(
    events: &[SocialEvent],
    now_secs: u64,
    half_life_hours: f64,
) -> Vec<EventCluster> {
    let half_life = if half_life_hours.is_finite() && half_life_hours > 0.0 {
        half_life_hours
    } else {
        48.0
    };
    let cutoff = now_secs.saturating_sub(TWO_WEEKS_SECS);
    let ln2 = std::f64::consts::LN_2;

    let mut recent: Vec<(&SocialEvent, HashSet<String>)> = events
        .iter()
        .filter(|e| e.timestamp_secs >= cutoff && e.timestamp_secs <= now_secs)
        .map(|e| {
            let tokens = extract_topic_tokens(&format!("{} {}", e.title, e.text));
            (e, tokens)
        })
        .collect();

    // Seed clusters from highest-engagement / newest events first for determinism.
    recent.sort_by(|a, b| {
        b.0.engagement
            .cmp(&a.0.engagement)
            .then_with(|| b.0.timestamp_secs.cmp(&a.0.timestamp_secs))
            .then_with(|| a.0.id.cmp(&b.0.id))
    });

    struct WorkingCluster<'a> {
        members: Vec<&'a SocialEvent>,
        tokens: HashSet<String>,
        token_counts: HashMap<String, usize>,
    }

    let mut clusters: Vec<WorkingCluster<'_>> = Vec::new();

    for (event, tokens) in recent {
        let mut best_idx: Option<(usize, f64)> = None;
        for (idx, cluster) in clusters.iter().enumerate() {
            let shared = tokens.intersection(&cluster.tokens).count();
            if shared == 0 {
                continue;
            }
            let union = tokens.union(&cluster.tokens).count().max(1);
            let jaccard = (shared as f64) / (union as f64);
            if (shared >= 2 || jaccard >= 0.34) && best_idx.is_none_or(|(_, best)| jaccard > best) {
                best_idx = Some((idx, jaccard));
            }
        }

        if let Some((idx, _)) = best_idx {
            let c = &mut clusters[idx];
            c.members.push(event);
            for tok in tokens {
                *c.token_counts.entry(tok.clone()).or_insert(0) += 1;
                c.tokens.insert(tok);
            }
        } else {
            let mut token_counts = HashMap::new();
            for tok in &tokens {
                token_counts.insert(tok.clone(), 1);
            }
            clusters.push(WorkingCluster {
                members: vec![event],
                tokens,
                token_counts,
            });
        }
    }

    let mut out: Vec<EventCluster> = clusters
        .into_iter()
        .map(|mut c| {
            c.members.sort_by(|a, b| {
                b.timestamp_secs
                    .cmp(&a.timestamp_secs)
                    .then_with(|| b.engagement.cmp(&a.engagement))
            });

            let rep = c
                .members
                .iter()
                .max_by_key(|m| (m.engagement, m.timestamp_secs))
                .expect("cluster has at least one member");

            let window_start_secs = c
                .members
                .iter()
                .map(|m| m.timestamp_secs)
                .min()
                .unwrap_or(rep.timestamp_secs);
            let window_end_secs = c
                .members
                .iter()
                .map(|m| m.timestamp_secs)
                .max()
                .unwrap_or(rep.timestamp_secs);

            let hotness_score: f64 = c
                .members
                .iter()
                .map(|m| {
                    let age_hours = (now_secs.saturating_sub(m.timestamp_secs) as f64) / 3_600.0;
                    let decay = (-ln2 * age_hours / half_life).exp();
                    let weight = 1.0 + (1.0 + m.engagement as f64).ln();
                    weight * decay
                })
                .sum();

            let mut kw_pairs: Vec<(String, usize)> = c.token_counts.into_iter().collect();
            kw_pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let keywords = kw_pairs.into_iter().take(5).map(|(k, _)| k).collect();

            EventCluster {
                id: rep.id.clone(),
                representative_title: rep.title.clone(),
                members: c.members.into_iter().cloned().collect(),
                window_start_secs,
                window_end_secs,
                hotness_score,
                keywords,
            }
        })
        .collect();

    out.sort_by(|a, b| {
        b.hotness_score
            .partial_cmp(&a.hotness_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

/// Zero-LLM lexicon sentiment scorer returning a bounded value in `-1.0..=1.0`.
#[must_use]
pub fn score_sentiment(text: &str) -> f64 {
    let tokens: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    if tokens.is_empty() {
        return 0.0;
    }

    let mut score = 0.0_f64;
    let mut hits = 0_usize;

    for (idx, tok) in tokens.iter().enumerate() {
        let base = sentiment_weight(tok);
        if base == 0.0 {
            continue;
        }
        let negated = (1..=2).any(|offset| idx >= offset && is_negation(&tokens[idx - offset]));
        score += if negated { -base * 0.85 } else { base };
        hits += 1;
    }

    if hits == 0 {
        return 0.0;
    }
    // Smooth saturation into [-1.0, 1.0].
    (score / (hits as f64 + 1.0)).clamp(-1.0, 1.0)
}

/// Deterministically classify buyer intent stage from text.
#[must_use]
pub fn tag_buyer_stage(text: &str) -> BuyerStage {
    let lower = text.to_ascii_lowercase();

    const BUYING: &[&str] = &[
        "ready to buy",
        "buying",
        "purchase",
        "pricing",
        "quote",
        "budget approved",
        "sign up",
        "subscribe",
        "enterprise plan",
        "recommend me",
        "what should i buy",
        "looking to pay",
    ];
    const SWITCHING: &[&str] = &[
        "switch from",
        "switching from",
        "migrating from",
        "migrate from",
        "moving away from",
        "leaving ",
        "replace ",
        "replacing ",
        "cancelled",
        "canceled",
        "ditching",
    ];
    const COMPARING: &[&str] = &[
        " vs ",
        " vs. ",
        "versus",
        "compare ",
        "comparison",
        "alternative to",
        "alternatives to",
        "better than",
        "pros and cons",
    ];
    const PROBLEM: &[&str] = &[
        "frustrated",
        "broken",
        "struggling with",
        "pain point",
        "doesn't work",
        "does not work",
        "keeps crashing",
        "too slow",
        "too expensive",
        "hate ",
        "buggy",
        "issue with",
        "problem with",
    ];

    if BUYING.iter().any(|p| lower.contains(p)) {
        BuyerStage::Buying
    } else if SWITCHING.iter().any(|p| lower.contains(p)) {
        BuyerStage::Switching
    } else if COMPARING.iter().any(|p| lower.contains(p)) {
        BuyerStage::Comparing
    } else if PROBLEM.iter().any(|p| lower.contains(p)) {
        BuyerStage::Problem
    } else {
        BuyerStage::Neutral
    }
}

fn sentiment_weight(tok: &str) -> f64 {
    match tok {
        "amazing" | "awesome" | "excellent" | "fantastic" | "outstanding" | "love" | "loved"
        | "brilliant" | "best" | "seamless" => 1.0,
        "great" | "good" | "fast" | "reliable" | "helpful" | "clean" | "happy" | "recommend"
        | "useful" | "smooth" | "solid" | "easy" | "impressive" | "like" | "works" => 0.7,
        "terrible" | "horrible" | "awful" | "worst" | "broken" | "scam" | "useless" | "trash"
        | "hate" | "hated" | "unusable" | "disaster" | "crash" | "crashes" | "crashing" => -1.0,
        "bad" | "slow" | "buggy" | "expensive" | "frustrating" | "frustrated" | "annoying"
        | "poor" | "worse" | "fail" | "failed" | "failing" | "issue" | "issues" | "problem"
        | "problems" | "difficult" | "painful" | "confusing" => -0.7,
        _ => 0.0,
    }
}

fn is_negation(tok: &str) -> bool {
    matches!(
        tok,
        "not" | "no" | "never" | "none" | "neither" | "hardly" | "barely"
    ) || tok.ends_with("n't")
}

fn extract_topic_tokens(text: &str) -> HashSet<String> {
    const STOP: &[&str] = &[
        "the", "and", "for", "with", "that", "this", "from", "are", "was", "were", "will", "have",
        "has", "had", "not", "but", "you", "your", "our", "all", "can", "who", "its", "into",
        "over", "more", "than", "also", "been", "about", "what", "when", "where", "which", "how",
        "new", "just", "now", "out", "use", "using",
    ];
    text.split(|c: char| !c.is_alphanumeric())
        .map(|s| s.to_ascii_lowercase())
        .filter(|tok| tok.len() >= 3 && !STOP.contains(&tok.as_str()))
        .collect()
}

/// Deterministic zero-dependency Jaccard similarity over normalized topic tokens.
#[must_use]
pub fn token_jaccard_similarity(a: &str, b: &str) -> f64 {
    let ta = extract_topic_tokens(a);
    let tb = extract_topic_tokens(b);
    if ta.is_empty() && tb.is_empty() {
        return 0.0;
    }
    let shared = ta.intersection(&tb).count();
    let union = ta.union(&tb).count().max(1);
    (shared as f64) / (union as f64)
}

/// Deterministic token-overlap / Jaccard trend clustering fallback returning groups of input indices.
#[must_use]
pub fn cluster_trend_labels_jaccard(
    labels: &[&str],
    min_jaccard: f64,
    min_overlap: usize,
) -> Vec<Vec<usize>> {
    let token_sets: Vec<HashSet<String>> = labels.iter().map(|s| extract_topic_tokens(s)).collect();
    let mut clusters: Vec<(Vec<usize>, HashSet<String>)> = Vec::new();

    for (idx, tokens) in token_sets.into_iter().enumerate() {
        let mut best: Option<(usize, f64)> = None;
        for (c_idx, (_, c_tokens)) in clusters.iter().enumerate() {
            let shared = tokens.intersection(c_tokens).count();
            if shared == 0 {
                continue;
            }
            let union = tokens.union(c_tokens).count().max(1);
            let jaccard = (shared as f64) / (union as f64);
            if (shared >= min_overlap.max(1) || jaccard >= min_jaccard)
                && best.is_none_or(|(_, score)| jaccard > score)
            {
                best = Some((c_idx, jaccard));
            }
        }
        if let Some((c_idx, _)) = best {
            clusters[c_idx].0.push(idx);
            clusters[c_idx].1.extend(tokens);
        } else {
            clusters.push((vec![idx], tokens));
        }
    }

    clusters.into_iter().map(|(idxs, _)| idxs).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_clustering_groups_2week_topics_drops_old_and_decays_hotness() {
        let now = 10_000_000_u64;
        let events = vec![
            SocialEvent {
                id: "e1".to_string(),
                title: "Rust async runtime release".to_string(),
                text: "Tokio benchmark improves throughput".to_string(),
                timestamp_secs: now - 3_600,
                engagement: 200,
            },
            SocialEvent {
                id: "e2".to_string(),
                title: "Tokio async runtime benchmark notes".to_string(),
                text: "Rust community discusses release".to_string(),
                timestamp_secs: now - 7_200,
                engagement: 80,
            },
            SocialEvent {
                id: "old".to_string(),
                title: "Rust async runtime old post".to_string(),
                text: "From three weeks ago".to_string(),
                timestamp_secs: now - (21 * 86_400),
                engagement: 999,
            },
            SocialEvent {
                id: "other".to_string(),
                title: "PostgreSQL vacuum tuning guide".to_string(),
                text: "Database storage maintenance".to_string(),
                timestamp_secs: now - 86_400,
                engagement: 100,
            },
        ];

        let clusters = cluster_events_with_decay(&events, now, 24.0);
        assert_eq!(clusters.len(), 2, "old event >14d must be excluded");
        assert_eq!(clusters[0].members.len(), 2);
        assert_eq!(clusters[0].id, "e1");
        assert!(clusters[0].hotness_score > clusters[1].hotness_score);
        assert!(clusters[0].keywords.iter().any(|k| k == "rust"));
    }

    #[test]
    fn sentiment_scorer_handles_polarity_and_negation() {
        let pos = score_sentiment("This tool is fast, reliable, and awesome!");
        let neg = score_sentiment("Terrible experience, keeps crashing and feels buggy.");
        let negated = score_sentiment("This is not good and never reliable.");
        let neutral = score_sentiment("The meeting starts at ten.");

        assert!(pos > 0.3, "expected positive score, got {pos}");
        assert!(neg < -0.3, "expected negative score, got {neg}");
        assert!(
            negated < 0.0,
            "negation should flip polarity, got {negated}"
        );
        assert_eq!(neutral, 0.0);
        assert!((-1.0..=1.0).contains(&pos));
        assert!((-1.0..=1.0).contains(&neg));
    }

    #[test]
    fn buyer_stage_tagger_classifies_all_stages() {
        assert_eq!(
            tag_buyer_stage("Ready to buy an enterprise plan, need pricing."),
            BuyerStage::Buying
        );
        assert_eq!(
            tag_buyer_stage("We are switching from LegacyCRM next quarter."),
            BuyerStage::Switching
        );
        assert_eq!(
            tag_buyer_stage("Looking for an alternative to FooBar vs Baz."),
            BuyerStage::Comparing
        );
        assert_eq!(
            tag_buyer_stage("So frustrated, our sync keeps crashing and is too slow."),
            BuyerStage::Problem
        );
        assert_eq!(
            tag_buyer_stage("Reading a tutorial about Rust lifetimes."),
            BuyerStage::Neutral
        );
    }

    #[test]
    fn jaccard_trend_clustering_fallback_is_deterministic() {
        let sim =
            token_jaccard_similarity("Rust async runtime benchmark", "Tokio rust async benchmark");
        assert!(sim >= 0.6, "expected high jaccard similarity, got {sim}");
        assert_eq!(token_jaccard_similarity("", ""), 0.0);

        let labels = [
            "Rust async runtime release",
            "Tokio async runtime notes",
            "PostgreSQL vacuum tuning guide",
        ];
        let clusters = cluster_trend_labels_jaccard(&labels, 0.34, 2);
        assert_eq!(clusters, vec![vec![0, 1], vec![2]]);
    }
}
