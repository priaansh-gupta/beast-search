#![forbid(unsafe_code)]
//! Canonical OS cache, models, data, and auth directory resolution for Beast Search.
//!
//! Centralizes path precedence so all crates resolve the same locations:
//!
//! - **Models cache dir** ([`default_models_dir`]):
//!   1. `BS_CACHE_DIR` -> `<BS_CACHE_DIR>/models`
//!   2. `XDG_CACHE_HOME` -> `<XDG_CACHE_HOME>/beast-search/models`
//!   3. Windows: `%LOCALAPPDATA%\beast-search\models` (or `%USERPROFILE%\AppData\Local\beast-search\models`)
//!   4. macOS: `~/Library/Caches/beast-search/models`
//!   5. Linux/other: `~/.cache/beast-search/models`
//! - **Cache dir** ([`default_cache_dir`]): same precedence without the `/models` suffix.
//! - **Data dir** ([`default_data_dir`]):
//!   1. `BS_DATA_DIR` -> `<BS_DATA_DIR>`
//!   2. `XDG_DATA_HOME` -> `<XDG_DATA_HOME>/beast-search`
//!   3. Windows: `%LOCALAPPDATA%\beast-search\data` (or `%USERPROFILE%\AppData\Local\beast-search\data`)
//!   4. macOS: `~/Library/Application Support/beast-search`
//!   5. Linux/other: `~/.local/share/beast-search`
//! - **Auth dir** ([`default_auth_dir`]):
//!   1. `BS_AUTH_DIR` -> `<BS_AUTH_DIR>`
//!   2. Fallback: `~/.beast-search/auth` (using `HOME`, then `USERPROFILE`, then `.`).

use std::path::PathBuf;

/// Application directory segment used under OS cache and data directories.
pub const APP_DIR_NAME: &str = "beast-search";

/// Subdirectory name under the cache directory storing downloaded local runtime models.
pub const MODELS_SUBDIR: &str = "models";

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|s| !s.is_empty())
}

fn current_home_env() -> Option<String> {
    std::env::var("HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            std::env::var("USERPROFILE")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
}

/// Resolves the canonical OS cache directory (`BS_CACHE_DIR` -> `XDG_CACHE_HOME` -> OS default).
#[must_use]
pub fn default_cache_dir() -> PathBuf {
    let bs_cache = std::env::var("BS_CACHE_DIR").ok();
    let xdg_cache = std::env::var("XDG_CACHE_HOME").ok();
    let local_app_data = std::env::var("LOCALAPPDATA").ok();
    let home = current_home_env();

    resolve_cache_dir_from(
        std::env::consts::OS,
        bs_cache.as_deref(),
        xdg_cache.as_deref(),
        local_app_data.as_deref(),
        home.as_deref(),
    )
}

/// Pure, env-free resolver for [`default_cache_dir`].
#[must_use]
pub fn resolve_cache_dir_from(
    target_os: &str,
    bs_cache_dir: Option<&str>,
    xdg_cache_home: Option<&str>,
    local_app_data: Option<&str>,
    home: Option<&str>,
) -> PathBuf {
    if let Some(dir) = non_empty(bs_cache_dir) {
        return PathBuf::from(dir);
    }
    if let Some(dir) = non_empty(xdg_cache_home) {
        return PathBuf::from(dir).join(APP_DIR_NAME);
    }
    if target_os.eq_ignore_ascii_case("windows") {
        if let Some(dir) = non_empty(local_app_data) {
            return PathBuf::from(dir).join(APP_DIR_NAME);
        }
        if let Some(h) = non_empty(home) {
            return PathBuf::from(h)
                .join("AppData")
                .join("Local")
                .join(APP_DIR_NAME);
        }
    } else if target_os.eq_ignore_ascii_case("macos") {
        if let Some(h) = non_empty(home) {
            return PathBuf::from(h)
                .join("Library")
                .join("Caches")
                .join(APP_DIR_NAME);
        }
    } else if let Some(h) = non_empty(home) {
        return PathBuf::from(h).join(".cache").join(APP_DIR_NAME);
    }
    PathBuf::from(".").join(".cache").join(APP_DIR_NAME)
}

/// Resolves the canonical models cache directory (`<cache_dir>/models`).
///
/// Precedence matches `W05`/`W14`:
/// `BS_CACHE_DIR` -> `XDG_CACHE_HOME` -> OS cache dir `beast-search/models`.
#[must_use]
pub fn default_models_dir() -> PathBuf {
    default_cache_dir().join(MODELS_SUBDIR)
}

/// Pure, env-free resolver for [`default_models_dir`].
#[must_use]
pub fn resolve_models_dir_from(
    target_os: &str,
    bs_cache_dir: Option<&str>,
    xdg_cache_home: Option<&str>,
    local_app_data: Option<&str>,
    home: Option<&str>,
) -> PathBuf {
    resolve_cache_dir_from(
        target_os,
        bs_cache_dir,
        xdg_cache_home,
        local_app_data,
        home,
    )
    .join(MODELS_SUBDIR)
}

/// Resolves the canonical OS data directory (`BS_DATA_DIR` -> `XDG_DATA_HOME` -> OS default).
#[must_use]
pub fn default_data_dir() -> PathBuf {
    let bs_data = std::env::var("BS_DATA_DIR").ok();
    let xdg_data = std::env::var("XDG_DATA_HOME").ok();
    let local_app_data = std::env::var("LOCALAPPDATA").ok();
    let home = current_home_env();

    resolve_data_dir_from(
        std::env::consts::OS,
        bs_data.as_deref(),
        xdg_data.as_deref(),
        local_app_data.as_deref(),
        home.as_deref(),
    )
}

/// Pure, env-free resolver for [`default_data_dir`].
#[must_use]
pub fn resolve_data_dir_from(
    target_os: &str,
    bs_data_dir: Option<&str>,
    xdg_data_home: Option<&str>,
    local_app_data: Option<&str>,
    home: Option<&str>,
) -> PathBuf {
    if let Some(dir) = non_empty(bs_data_dir) {
        return PathBuf::from(dir);
    }
    if let Some(dir) = non_empty(xdg_data_home) {
        return PathBuf::from(dir).join(APP_DIR_NAME);
    }
    if target_os.eq_ignore_ascii_case("windows") {
        if let Some(dir) = non_empty(local_app_data) {
            return PathBuf::from(dir).join(APP_DIR_NAME).join("data");
        }
        if let Some(h) = non_empty(home) {
            return PathBuf::from(h)
                .join("AppData")
                .join("Local")
                .join(APP_DIR_NAME)
                .join("data");
        }
    } else if target_os.eq_ignore_ascii_case("macos") {
        if let Some(h) = non_empty(home) {
            return PathBuf::from(h)
                .join("Library")
                .join("Application Support")
                .join(APP_DIR_NAME);
        }
    } else if let Some(h) = non_empty(home) {
        return PathBuf::from(h)
            .join(".local")
            .join("share")
            .join(APP_DIR_NAME);
    }
    PathBuf::from(".")
        .join(".local")
        .join("share")
        .join(APP_DIR_NAME)
}

/// Resolves the canonical local auth directory (`BS_AUTH_DIR`, else `~/.beast-search/auth`).
#[must_use]
pub fn default_auth_dir() -> PathBuf {
    let bs_auth = std::env::var("BS_AUTH_DIR").ok();
    let home = current_home_env();
    resolve_auth_dir_from(bs_auth.as_deref(), home.as_deref())
}

/// Pure, env-free resolver for [`default_auth_dir`].
#[must_use]
pub fn resolve_auth_dir_from(bs_auth_dir: Option<&str>, home: Option<&str>) -> PathBuf {
    if let Some(dir) = non_empty(bs_auth_dir) {
        return PathBuf::from(dir);
    }
    let base = non_empty(home).map_or_else(|| PathBuf::from("."), PathBuf::from);
    base.join(".beast-search").join("auth")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_dir_precedence_bs_cache_over_xdg_over_os_default() {
        let p = resolve_models_dir_from(
            "linux",
            Some("/custom/cache"),
            Some("/xdg/cache"),
            Some("C:\\LocalAppData"),
            Some("/home/user"),
        );
        assert_eq!(p, PathBuf::from("/custom/cache").join("models"));

        let p = resolve_models_dir_from(
            "windows",
            Some("   "),
            Some("/xdg/cache"),
            Some("C:\\LocalAppData"),
            Some("C:\\Users\\u"),
        );
        assert_eq!(
            p,
            PathBuf::from("/xdg/cache")
                .join("beast-search")
                .join("models")
        );

        let p = resolve_models_dir_from(
            "windows",
            None,
            Some(""),
            Some("C:\\LocalAppData"),
            Some("C:\\Users\\u"),
        );
        assert_eq!(
            p,
            PathBuf::from("C:\\LocalAppData")
                .join("beast-search")
                .join("models")
        );

        let p = resolve_models_dir_from("macos", None, None, None, Some("/Users/u"));
        assert_eq!(
            p,
            PathBuf::from("/Users/u")
                .join("Library")
                .join("Caches")
                .join("beast-search")
                .join("models")
        );

        let p = resolve_models_dir_from("linux", None, None, None, Some("/home/u"));
        assert_eq!(
            p,
            PathBuf::from("/home/u")
                .join(".cache")
                .join("beast-search")
                .join("models")
        );
    }

    #[test]
    fn windows_cache_falls_back_to_userprofile_appdata_local() {
        let p = resolve_models_dir_from("windows", None, None, None, Some("C:\\Users\\alice"));
        assert_eq!(
            p,
            PathBuf::from("C:\\Users\\alice")
                .join("AppData")
                .join("Local")
                .join("beast-search")
                .join("models")
        );
    }

    #[test]
    fn data_dir_precedence_across_os() {
        assert_eq!(
            resolve_data_dir_from(
                "linux",
                Some("/custom/data"),
                Some("/xdg/data"),
                None,
                Some("/home/u")
            ),
            PathBuf::from("/custom/data")
        );
        assert_eq!(
            resolve_data_dir_from("linux", None, Some("/xdg/data"), None, Some("/home/u")),
            PathBuf::from("/xdg/data").join("beast-search")
        );
        assert_eq!(
            resolve_data_dir_from(
                "windows",
                None,
                None,
                Some("C:\\LocalAppData"),
                Some("C:\\Users\\u")
            ),
            PathBuf::from("C:\\LocalAppData")
                .join("beast-search")
                .join("data")
        );
        assert_eq!(
            resolve_data_dir_from("macos", None, None, None, Some("/Users/u")),
            PathBuf::from("/Users/u")
                .join("Library")
                .join("Application Support")
                .join("beast-search")
        );
        assert_eq!(
            resolve_data_dir_from("linux", None, None, None, Some("/home/u")),
            PathBuf::from("/home/u")
                .join(".local")
                .join("share")
                .join("beast-search")
        );
    }

    #[test]
    fn auth_dir_respects_override_and_defaults_to_home_dot_beast_search() {
        assert_eq!(
            resolve_auth_dir_from(Some("/override/auth"), Some("/home/u")),
            PathBuf::from("/override/auth")
        );
        assert_eq!(
            resolve_auth_dir_from(Some("  "), Some("/home/u")),
            PathBuf::from("/home/u").join(".beast-search").join("auth")
        );
        assert_eq!(
            resolve_auth_dir_from(None, None),
            PathBuf::from(".").join(".beast-search").join("auth")
        );
    }
}
