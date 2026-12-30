//! Pure safe Rust 64-bit FNV-1a token SimHash for near-duplicate page detection.
//!
//! Provides a bounded FIFO [`SimHashFilter`] so crawls can skip duplicate or
//! near-duplicate boilerplate pages without unbounded memory growth.

use std::collections::VecDeque;

/// Default maximum Hamming distance for considering two 64-bit SimHash
/// fingerprints near-duplicates.
pub const DEFAULT_SIMHASH_HAMMING_THRESHOLD: u32 = 3;

const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0100_0000_01b3;

/// Computes a 64-bit FNV-1a token SimHash fingerprint for `text`.
///
/// Splits `text` on non-alphanumeric boundaries, lowercases tokens, hashes each
/// token with 64-bit FNV-1a, and projects the per-bit signed sum onto a `u64`.
/// Returns `0` when `text` contains no alphanumeric tokens.
#[optimize(speed)]
#[must_use]
pub fn simhash64(text: &str) -> u64 {
    let mut weights = [0_i64; 64];
    let mut saw_token = false;

    for token in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
    {
        saw_token = true;
        let h = mix_hash64(fnv1a_64_lower(token));
        for (bit, weight) in weights.iter_mut().enumerate() {
            if (h >> bit) & 1 == 1 {
                *weight += 1;
            } else {
                *weight -= 1;
            }
        }
    }

    if !saw_token {
        return 0;
    }

    let mut fingerprint = 0_u64;
    for (bit, &weight) in weights.iter().enumerate() {
        if weight > 0 {
            fingerprint |= 1_u64 << bit;
        }
    }
    fingerprint
}

/// Computes the bitwise Hamming distance between two 64-bit SimHash values.
#[must_use]
pub const fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// Returns `true` when `a` and `b` are within `max_distance` bits of each other.
#[must_use]
pub const fn is_near_duplicate(a: u64, b: u64, max_distance: u32) -> bool {
    hamming_distance(a, b) <= max_distance
}

/// Bounded FIFO filter tracking recent 64-bit SimHash fingerprints to skip
/// near-duplicate pages during crawling.
#[derive(Debug, Clone)]
pub struct SimHashFilter {
    threshold: u32,
    max_entries: usize,
    seen: VecDeque<u64>,
}

impl SimHashFilter {
    /// Creates a new [`SimHashFilter`] with a configurable Hamming `threshold`
    /// and maximum retained fingerprint count (`max_entries`, clamped to `>= 1`).
    #[must_use]
    pub fn new(threshold: u32, max_entries: usize) -> Self {
        let cap = max_entries.max(1);
        Self {
            threshold,
            max_entries: cap,
            seen: VecDeque::with_capacity(cap.min(1024)),
        }
    }

    /// Creates a new [`SimHashFilter`] using [`DEFAULT_SIMHASH_HAMMING_THRESHOLD`].
    #[must_use]
    pub fn with_default_threshold(max_entries: usize) -> Self {
        Self::new(DEFAULT_SIMHASH_HAMMING_THRESHOLD, max_entries)
    }

    /// Returns the configured Hamming distance threshold.
    #[must_use]
    pub const fn threshold(&self) -> u32 {
        self.threshold
    }

    /// Returns the number of fingerprints currently retained.
    #[must_use]
    pub fn len(&self) -> usize {
        self.seen.len()
    }

    /// Returns `true` if no fingerprints are currently retained.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }

    /// Checks whether `text` is a near-duplicate of any retained page fingerprint.
    ///
    /// Returns `true` if `text` should be skipped as a near-duplicate. Otherwise
    /// records its fingerprint (evicting the oldest entry when full) and returns
    /// `false`. Tokenless/whitespace-only text always returns `false` without
    /// inserting a fingerprint.
    pub fn check_and_insert(&mut self, text: &str) -> bool {
        if !text.chars().any(char::is_alphanumeric) {
            return false;
        }
        self.check_and_insert_hash(simhash64(text))
    }

    /// Checks whether a precomputed `hash` is within `self.threshold` bits of any
    /// retained fingerprint.
    ///
    /// Returns `true` if `hash` is a near-duplicate (without modifying `seen`);
    /// otherwise inserts `hash` (evicting the oldest entry when full) and
    /// returns `false`.
    pub fn check_and_insert_hash(&mut self, hash: u64) -> bool {
        if self
            .seen
            .iter()
            .any(|&existing| is_near_duplicate(existing, hash, self.threshold))
        {
            return true;
        }
        if self.seen.len() >= self.max_entries {
            self.seen.pop_front();
        }
        self.seen.push_back(hash);
        false
    }
}

fn fnv1a_64_lower(token: &str) -> u64 {
    let mut hash = FNV_OFFSET_BASIS_64;
    let mut buf = [0_u8; 4];
    for ch in token.chars().flat_map(char::to_lowercase) {
        let encoded = ch.encode_utf8(&mut buf);
        for &b in encoded.as_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV_PRIME_64);
        }
    }
    hash
}

/// Avalanche bit-mixer using Rust `1.101.0` checked `funnel_shl`/`funnel_shr`
/// so short FNV-1a token hashes spread evenly across all 64 SimHash bit lanes.
#[inline]
const fn mix_hash64(h: u64) -> u64 {
    let shifted = h.funnel_shl(h.wrapping_mul(FNV_PRIME_64), 17);
    let folded = (h ^ shifted).funnel_shr(h, 23);
    folded.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_and_case_folded_text_have_zero_distance() {
        let a = simhash64("Beast Search crawler skips duplicate boilerplate pages reliably.");
        let b = simhash64("beast search crawler skips duplicate boilerplate pages reliably");
        assert_eq!(hamming_distance(a, b), 0);
        assert!(is_near_duplicate(a, b, 0));
    }

    #[test]
    fn empty_or_punctuation_only_text_is_zero_and_not_skipped() {
        assert_eq!(simhash64(""), 0);
        assert_eq!(simhash64("   --- !!! \n\t "), 0);

        let mut filter = SimHashFilter::with_default_threshold(16);
        assert!(!filter.check_and_insert(""));
        assert!(!filter.check_and_insert("   ...  "));
        assert!(filter.is_empty());
    }

    #[test]
    fn detects_near_duplicates_and_respects_threshold() {
        let base = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu \
                    nu xi omicron pi rho sigma tau upsilon phi chi psi omega \
                    documentation navigation footer copyright privacy terms cookies";
        let near = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu \
                    nu xi omicron pi rho sigma tau upsilon phi chi psi omega \
                    documentation navigation footer copyright privacy terms policy";
        let different = "rust async tokio runtime hyper tcp socket tls certificate \
                         allocator arena buffer channel mutex rwlock semaphore stream";

        let h_base = simhash64(base);
        let h_near = simhash64(near);
        let h_diff = simhash64(different);

        let dist_near = hamming_distance(h_base, h_near);
        let dist_diff = hamming_distance(h_base, h_diff);
        assert!(dist_near < dist_diff);

        let mut strict = SimHashFilter::new(0, 10);
        assert!(!strict.check_and_insert_hash(h_base));
        if dist_near > 0 {
            assert!(!strict.check_and_insert_hash(h_near));
        }

        let mut tolerant = SimHashFilter::new(dist_near, 10);
        assert!(!tolerant.check_and_insert(base));
        assert!(tolerant.check_and_insert(near));
    }

    #[test]
    fn evicts_oldest_fingerprint_when_bounded_capacity_is_reached() {
        let mut filter = SimHashFilter::new(0, 2);
        assert!(!filter.check_and_insert_hash(0b0001));
        assert!(!filter.check_and_insert_hash(0b0010));
        assert_eq!(filter.len(), 2);

        // Third distinct hash evicts 0b0001.
        assert!(!filter.check_and_insert_hash(0b0100));
        assert_eq!(filter.len(), 2);

        // 0b0010 is still retained; 0b0001 is no longer detected as duplicate.
        assert!(filter.check_and_insert_hash(0b0010));
        assert!(!filter.check_and_insert_hash(0b0001));
    }

    #[test]
    fn funnel_mixer_is_deterministic_and_non_degenerate() {
        let h1 = mix_hash64(fnv1a_64_lower("alpha"));
        let h2 = mix_hash64(fnv1a_64_lower("alphb"));
        assert_eq!(h1, mix_hash64(fnv1a_64_lower("alpha")));
        assert_ne!(h1, h2);
        assert!(hamming_distance(h1, h2) >= 10);
    }
}
