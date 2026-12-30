//! Outbound link extraction and domain filtering helpers.

use std::collections::HashSet;

use tokio::sync::Mutex;
use url::Url;

pub(crate) struct ScratchPool {
    buffers: Mutex<Vec<String>>,
    cap: usize,
}

impl ScratchPool {
    pub(crate) fn new(cap: usize) -> Self {
        Self {
            buffers: Mutex::new((0..cap).map(|_| String::with_capacity(8192)).collect()),
            cap,
        }
    }

    pub(crate) async fn checkout(&self) -> String {
        self.buffers
            .lock()
            .await
            .pop()
            .unwrap_or_else(|| String::with_capacity(8192))
    }

    pub(crate) async fn checkin(&self, mut buf: String) {
        buf.clear();
        if buf.capacity() > 256 * 1024 {
            buf.shrink_to(32 * 1024);
        }
        let mut guard = self.buffers.lock().await;
        if guard.len() < self.cap {
            guard.push(buf);
        }
    }
}

const IGNORED_EXTENSIONS: &[&str] = &[
    "7z", "7zip", "apk", "avi", "bin", "bmp", "bz2", "css", "dmg", "doc", "docx", "eot", "exe",
    "flv", "gif", "gz", "ico", "iso", "jar", "jpeg", "jpg", "js", "m4a", "m4v", "mid", "mov",
    "mp3", "mp4", "mpg", "ogg", "otf", "pdf", "png", "ppt", "pptx", "ps", "rar", "rss", "sh",
    "svg", "swf", "tar", "tif", "tiff", "ttf", "wav", "webm", "webp", "wma", "wmv", "woff",
    "woff2", "xls", "xlsx", "xz", "zip",
];

pub(crate) fn filter_links(
    raw_links: Vec<String>,
    allowed_domains: &[String],
) -> (Vec<String>, usize) {
    let mut out = Vec::new();
    let mut local_seen = HashSet::new();
    let mut offsite = 0_usize;

    for raw in raw_links {
        let Ok(resolved) = Url::parse(&raw) else {
            continue;
        };
        if !matches!(resolved.scheme(), "http" | "https") {
            continue;
        }
        if has_ignored_extension(resolved.path()) {
            continue;
        }
        if bs_core::url_norm::is_crawl_trap(resolved.as_str()) {
            continue;
        }
        if !is_domain_allowed(resolved.host_str(), allowed_domains) {
            offsite += 1;
            continue;
        }
        let s = resolved.to_string();
        if local_seen.insert(s.clone()) {
            out.push(s);
        }
    }
    (out, offsite)
}

pub(crate) fn has_ignored_extension(path: &str) -> bool {
    let last_seg = path.rsplit('/').next().unwrap_or("");
    let Some((_, ext)) = last_seg.rsplit_once('.') else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    IGNORED_EXTENSIONS.contains(&lower.as_str())
}

fn is_domain_allowed(host: Option<&str>, allowed_domains: &[String]) -> bool {
    if allowed_domains.is_empty() {
        return true;
    }
    let Some(host) = host else {
        return false;
    };
    let host_lower = host.to_ascii_lowercase();
    allowed_domains.iter().any(|allowed| {
        let a = allowed.trim().to_ascii_lowercase();
        !a.is_empty() && (host_lower == a || host_lower.ends_with(&format!(".{a}")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_links_skips_crawl_traps_and_preserves_normal_urls() {
        let raw = vec![
            "https://example.com/docs/intro".to_string(),
            "https://example.com/shop?filter=a&sort=price&color=red&size=m".to_string(),
            "https://example.com/calendar/events?month=2026-01".to_string(),
            "https://example.com/items?page=120".to_string(),
            "https://example.com/blog/page/2".to_string(),
        ];
        let (kept, offsite) = filter_links(raw, &["example.com".to_string()]);
        assert_eq!(offsite, 0);
        assert_eq!(
            kept,
            vec![
                "https://example.com/docs/intro",
                "https://example.com/blog/page/2",
            ]
        );
    }
}
