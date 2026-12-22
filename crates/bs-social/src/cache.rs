#![forbid(unsafe_code)]
//! Bounded file-based TTL cache re-exported from [`bs_core::cache`].

pub use bs_core::cache::{
    DEFAULT_FILE_CACHE_MAX_BYTES as DEFAULT_CACHE_MAX_BYTES,
    DEFAULT_FILE_CACHE_MAX_ENTRIES as DEFAULT_CACHE_MAX_ENTRIES,
    DEFAULT_FILE_CACHE_TTL as DEFAULT_CACHE_TTL, FileCache,
};
