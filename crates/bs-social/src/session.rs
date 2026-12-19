#![forbid(unsafe_code)]
//! Optional session and cookie configuration for social platform requests.
//!
//! Zero cookies are required by default. All environment variables and cookie files
//! are strictly optional and used only when explicitly configured by the user.

use std::collections::HashSet;

use bs_core::traits::FetchRequest;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Optional session credentials loaded from environment variables and/or a cookie file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocialSessionConfig {
    /// Optional X/Twitter `auth_token` cookie (`BS_X_AUTH_TOKEN`).
    pub x_auth_token: Option<String>,
    /// Optional X/Twitter `ct0` CSRF cookie (`BS_X_CT0`).
    pub x_ct0: Option<String>,
    /// Optional LinkedIn `li_at` session cookie (`BS_LI_AT`).
    pub linkedin_li_at: Option<String>,
    /// Optional Instagram `sessionid` cookie (`BS_IG_SESSIONID`).
    pub instagram_sessionid: Option<String>,
    /// Optional TikTok session cookie (`BS_TIKTOK_SESSION`).
    pub tiktok_session: Option<String>,
    /// Optional Reddit OAuth bearer token (`BS_REDDIT_OAUTH`).
    pub reddit_oauth: Option<String>,
    /// Optional path to a cookie file (`BS_COOKIES_FILE`).
    pub cookies_file: Option<String>,
    /// Parsed cookies loaded from `cookies_file` (or supplied programmatically).
    #[serde(default)]
    pub parsed_cookies: Vec<(String, String)>,
}

impl SocialSessionConfig {
    /// Loads optional session credentials from environment variables.
    ///
    /// Missing or empty variables are ignored; no credentials are required by default.
    #[must_use]
    pub fn from_env() -> Self {
        let cookies_file = read_env("BS_COOKIES_FILE");
        let parsed_cookies = cookies_file
            .as_deref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|raw| parse_cookies(&raw))
            .unwrap_or_default();
        Self {
            x_auth_token: read_env("BS_X_AUTH_TOKEN"),
            x_ct0: read_env("BS_X_CT0"),
            linkedin_li_at: read_env("BS_LI_AT"),
            instagram_sessionid: read_env("BS_IG_SESSIONID"),
            tiktok_session: read_env("BS_TIKTOK_SESSION"),
            reddit_oauth: read_env("BS_REDDIT_OAUTH"),
            cookies_file,
            parsed_cookies,
        }
    }

    /// Returns the configured Reddit OAuth bearer token, if non-empty.
    #[must_use]
    pub fn reddit_oauth_token(&self) -> Option<&str> {
        self.reddit_oauth
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    /// Returns `true` if any cookie or token relevant to `platform` is configured.
    #[must_use]
    pub fn has_auth_for(&self, platform: &str) -> bool {
        if platform == "reddit" && self.reddit_oauth_token().is_some() {
            return true;
        }
        !self.cookies_for_platform(platform).is_empty()
    }

    /// Returns optional cookies configured for the given platform identifier.
    ///
    /// Platform-specific env vars take precedence over duplicate names in `parsed_cookies`.
    #[must_use]
    pub fn cookies_for_platform(&self, platform: &str) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        let mut push_unique = |name: &str, value: &str| {
            let k = name.trim();
            let v = value.trim();
            if !k.is_empty() && !v.is_empty() && seen.insert(k.to_string()) {
                out.push((k.to_string(), v.to_string()));
            }
        };

        match platform {
            "x" => {
                if let Some(tok) = self.x_auth_token.as_deref() {
                    push_unique("auth_token", tok);
                }
                if let Some(ct0) = self.x_ct0.as_deref() {
                    push_unique("ct0", ct0);
                }
            }
            "linkedin" => {
                if let Some(li_at) = self.linkedin_li_at.as_deref() {
                    push_unique("li_at", li_at);
                }
            }
            "instagram" => {
                if let Some(sid) = self.instagram_sessionid.as_deref() {
                    push_unique("sessionid", sid);
                }
            }
            "tiktok" => {
                if let Some(sid) = self.tiktok_session.as_deref() {
                    push_unique("sessionid", sid);
                }
            }
            _ => {}
        }

        for (k, v) in &self.parsed_cookies {
            push_unique(k, v);
        }

        out
    }

    /// Attaches caller-supplied `extra_cookies` and any configured session cookies
    /// for `platform` onto `req`, preserving caller precedence on name collisions.
    pub fn apply_to_request(
        &self,
        req: &mut FetchRequest,
        platform: &str,
        extra_cookies: &[(String, String)],
    ) {
        let mut seen: HashSet<String> = req.cookies.iter().map(|(k, _)| k.clone()).collect();
        for (k, v) in extra_cookies {
            if !k.trim().is_empty() && !v.trim().is_empty() && seen.insert(k.clone()) {
                req.cookies.push((k.clone(), v.clone()));
            }
        }
        for (k, v) in self.cookies_for_platform(platform) {
            if seen.insert(k.clone()) {
                req.cookies.push((k, v));
            }
        }
    }
}

/// Parses cookies from JSON (object or array), Netscape tab-separated format,
/// or an HTTP `Cookie:` header string.
#[must_use]
pub fn parse_cookies(raw: &str) -> Vec<(String, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if (trimmed.starts_with('{') || trimmed.starts_with('['))
        && let Ok(val) = serde_json::from_str::<Value>(trimmed)
    {
        let parsed = parse_json_cookies(&val);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    if trimmed.lines().any(|line| {
        let l = line.trim();
        !l.is_empty() && !l.starts_with('#') && l.split('\t').count() >= 7
    }) {
        return parse_netscape_cookies(trimmed);
    }
    parse_header_cookies(trimmed)
}

fn parse_json_cookies(val: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                if let Some(s) = v.as_str() {
                    push_pair(&mut out, k, s);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                let Some(obj) = item.as_object() else {
                    continue;
                };
                if let (Some(name), Some(value)) = (
                    obj.get("name").and_then(Value::as_str),
                    obj.get("value").and_then(Value::as_str),
                ) {
                    push_pair(&mut out, name, value);
                }
            }
        }
        _ => {}
    }
    out
}

fn parse_netscape_cookies(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() >= 7 {
            push_pair(&mut out, cols[5], cols[6]);
        }
    }
    out
}

fn parse_header_cookies(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let stripped = line
            .trim()
            .strip_prefix("Cookie:")
            .or_else(|| line.trim().strip_prefix("cookie:"))
            .unwrap_or_else(|| line.trim());
        for part in stripped.split(';') {
            if let Some((k, v)) = part.split_once('=') {
                push_pair(&mut out, k, v);
            }
        }
    }
    out
}

fn push_pair(out: &mut Vec<(String, String)>, name: &str, value: &str) {
    let k = name.trim();
    let v = value.trim();
    if !k.is_empty() && !v.is_empty() {
        out.push((k.to_string(), v.to_string()));
    }
}

fn read_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_object_and_array_cookies() {
        let obj = parse_cookies(r#"{"auth_token":"abc","ct0":"def"}"#);
        assert_eq!(obj.len(), 2);
        assert!(obj.contains(&("auth_token".to_string(), "abc".to_string())));

        let arr = parse_cookies(
            r#"[{"name":"li_at","value":"xyz","domain":".linkedin.com"},{"name":"empty","value":""}]"#,
        );
        assert_eq!(arr, vec![("li_at".to_string(), "xyz".to_string())]);
    }

    #[test]
    fn parses_netscape_and_header_cookies() {
        let netscape = "\
# Netscape HTTP Cookie File
.x.com\tTRUE\t/\tTRUE\t1800000000\tauth_token\ttok123
.x.com\tTRUE\t/\tTRUE\t1800000000\tct0\tcsrf456
";
        let parsed = parse_cookies(netscape);
        assert_eq!(
            parsed,
            vec![
                ("auth_token".to_string(), "tok123".to_string()),
                ("ct0".to_string(), "csrf456".to_string()),
            ]
        );

        let header = parse_cookies("Cookie: sessionid=s123; csrftoken=c456");
        assert_eq!(
            header,
            vec![
                ("sessionid".to_string(), "s123".to_string()),
                ("csrftoken".to_string(), "c456".to_string()),
            ]
        );
    }

    #[test]
    fn platform_cookie_selection_and_precedence() {
        let cfg = SocialSessionConfig {
            x_auth_token: Some("env_tok".to_string()),
            x_ct0: Some("env_ct0".to_string()),
            parsed_cookies: vec![
                ("auth_token".to_string(), "file_tok".to_string()),
                ("other".to_string(), "val".to_string()),
            ],
            ..SocialSessionConfig::default()
        };
        let x_cookies = cfg.cookies_for_platform("x");
        assert_eq!(
            x_cookies,
            vec![
                ("auth_token".to_string(), "env_tok".to_string()),
                ("ct0".to_string(), "env_ct0".to_string()),
                ("other".to_string(), "val".to_string()),
            ]
        );

        let mut req = FetchRequest::get("https://x.com/rustlang");
        cfg.apply_to_request(
            &mut req,
            "x",
            &[("auth_token".to_string(), "caller_tok".to_string())],
        );
        assert_eq!(
            req.cookies[0],
            ("auth_token".to_string(), "caller_tok".to_string())
        );
        assert_eq!(req.cookies[1], ("ct0".to_string(), "env_ct0".to_string()));
    }
}
