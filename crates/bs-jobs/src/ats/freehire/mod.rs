#![forbid(unsafe_code)]
//! Unified catalog of zero-key, unauthenticated public job sources adapted from
//! `strelov1/freehire` (MIT). Licensed under `AGPL-3.0-only` as part of Beast Search.
//!
//! Each entry is `(name, format, method, endpoint_or_url_template, notes)`.

pub mod batch;
pub mod catalog_a_e;
pub mod catalog_f_m;
pub mod catalog_n_s;
pub mod catalog_t_z;
pub mod runner;

pub use batch::{
    FreehireBatchConfig, FreehireBatchReport, FreehireSourceOutcome, deduplicate_jobs,
    filter_sources_by_format, format_breakdown,
};
pub use catalog_a_e::{SOURCES_A_E, count_a_e, skipped_a_e};
pub use catalog_f_m::{SOURCES_F_M, count_f_m, skipped_f_m};
pub use catalog_n_s::{SOURCES_N_S, count_n_s, skipped_n_s};
pub use catalog_t_z::{SOURCES_T_Z, count_t_z, skipped_t_z};
pub use runner::{
    FreehireFormat, FreehireQuery, FreehireSourceSpec, execute_source, expand_endpoint_template,
    parse_source_response,
};

/// Metadata tuple for a single cataloged public job source:
/// `(name, format, method, endpoint_or_url_template, notes)`.
pub type FreehireSourceEntry = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

/// Returns all cataloged clean zero-key sources across `a..=z`.
#[must_use]
pub fn all_sources() -> Vec<FreehireSourceEntry> {
    let mut out = Vec::with_capacity(total_count());
    out.extend_from_slice(SOURCES_A_E);
    out.extend_from_slice(SOURCES_F_M);
    out.extend_from_slice(SOURCES_N_S);
    out.extend_from_slice(SOURCES_T_Z);
    out
}

/// Returns the total count of cataloged clean zero-key sources.
#[must_use]
pub fn total_count() -> usize {
    count_a_e() + count_f_m() + count_n_s() + count_t_z()
}

/// Looks up a source entry by exact name (case-insensitive).
#[must_use]
pub fn find_source(name: &str) -> Option<FreehireSourceEntry> {
    let needle = name.trim();
    SOURCES_A_E
        .iter()
        .chain(SOURCES_F_M.iter())
        .chain(SOURCES_N_S.iter())
        .chain(SOURCES_T_Z.iter())
        .find(|entry| entry.0.eq_ignore_ascii_case(needle))
        .copied()
}

/// Returns all skipped adapters and the reason each was excluded.
#[must_use]
pub fn all_skipped() -> Vec<(&'static str, &'static str)> {
    let mut out = Vec::with_capacity(skipped_count());
    out.extend_from_slice(skipped_a_e());
    out.extend_from_slice(skipped_f_m());
    out.extend_from_slice(skipped_n_s());
    out.extend_from_slice(skipped_t_z());
    out
}

/// Returns the total count of skipped adapters across all shards.
#[must_use]
pub fn skipped_count() -> usize {
    skipped_a_e().len() + skipped_f_m().len() + skipped_n_s().len() + skipped_t_z().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_count_matches_expected_sum() {
        assert_eq!(total_count(), 399);
        assert_eq!(all_sources().len(), 399);
        assert_eq!(all_skipped().len(), skipped_count());
    }

    #[test]
    fn find_source_looks_up_case_insensitively() {
        let first = SOURCES_A_E
            .first()
            .expect("catalog_a_e should not be empty");
        let found = find_source(&first.0.to_ascii_uppercase());
        assert_eq!(found, Some(*first));
        assert!(find_source("__definitely_missing_source__").is_none());
    }
}
