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

/// Normalized lowercase "next page" / "load more" tokens across 80+ languages.
const PAGINATION_TOKENS: &[&str] = &[
    // English & variants
    "next",
    "next page",
    "load more",
    "show more",
    "view more",
    "more results",
    // Spanish / Portuguese / French / Italian / Romanian / Catalan / Galician
    "siguiente",
    "cargar más",
    "ver más",
    "próxima",
    "proxima",
    "próximo",
    "proximo",
    "carregar mais",
    "suivant",
    "voir plus",
    "charger plus",
    "successiva",
    "avanti",
    "carica altro",
    "următoarea",
    "urmatoarea",
    "següent",
    "seguent",
    "seguinte",
    // German / Dutch / Afrikaans / Nordic
    "nächste",
    "nachste",
    "weiter",
    "mehr laden",
    "mehr anzeigen",
    "volgende",
    "meer laden",
    "volgende bladsy",
    "nästa",
    "nasta",
    "neste",
    "næste",
    "naeste",
    "seuraava",
    "næsta síða",
    "lataa lisää",
    // Slavic / Baltic
    "następna",
    "nastepna",
    "dalej",
    "więcej",
    "следующая",
    "далее",
    "показать ещё",
    "показать еще",
    "загрузить ещё",
    "наступна",
    "далі",
    "další",
    "dalsi",
    "ďalšia",
    "следваща",
    "sljedeća",
    "sljedeca",
    "naslednja",
    "следећа",
    "kitas",
    "nākamā",
    "järgmine",
    "наступная",
    "sljedeći",
    // Greek / Turkish / Hungarian / Albanian / Basque
    "επόμενη",
    "επόμενο",
    "sonraki",
    "daha fazla",
    "következő",
    "kovetkezo",
    "további",
    "tjetër",
    "hurrengoa",
    "li jmiss",
    // Semitic / Middle East / Central Asia
    "التالي",
    "المزيد",
    "تحميل المزيد",
    "הבא",
    "טען עוד",
    "بعدی",
    "بیشتر",
    "اگلا",
    "مزید",
    "келесі",
    "keyingi",
    "кийинки",
    "հաջորդ",
    "შემდეგი",
    "növbəti",
    // South Asian
    "अगला",
    "और लोड करें",
    "अधिक दिखाएं",
    "পরবর্তী",
    "আরও দেখুন",
    "அடுத்தது",
    "తదుపరి",
    "ಮುಂದಿನ",
    "അടുത്തത്",
    "पुढील",
    "આગળ",
    "ਅਗਲਾ",
    "ପରବର୍ତ୍ତୀ",
    "अर्को",
    "ඊළඟ",
    "အောက်တစ်မျက်နှာ",
    "បន្ទាប់",
    "ຕໍ່ໄປ",
    // East & Southeast Asian
    "次へ",
    "もっと見る",
    "さらに表示",
    "下一页",
    "下一頁",
    "加载更多",
    "載入更多",
    "다음",
    "더 보기",
    "tiếp",
    "tiếp theo",
    "xem thêm",
    "ถัดไป",
    "โหลดเพิ่ม",
    "berikutnya",
    "selanjutnya",
    "muat lebih",
    "seterusnya",
    "susunod",
    // African
    "inayofuata",
    "gaba",
    "òsí",
    "esu",
    "zò",
    "katika",
    "kurikira",
    "ቀጣይ",
    "ka xigta",
    "manaraka",
    "okulako",
    // Celtic / Constructed / Others
    "ar aghaidh",
    "nesaf",
    "an ath",
    "sekva",
    "daļa",
    "më shumë",
];

/// Ancestor class/role/attribute tokens indicating a carousel/gallery/slider (NOT pagination).
const CAROUSEL_EXCLUSIONS: &[&str] = &[
    "carousel",
    "slider",
    "swiper",
    "slick",
    "lightbox",
    "gallery",
    "hero-banner",
    "role=\"tablist\"",
    "data-slide",
];

/// Returns `true` when the raw link/button text matches a known pagination token
/// and is NOT inside a carousel, slider, lightbox, or gallery container.
#[must_use]
pub fn is_pagination_control(label: &str, ancestor_context: &str) -> bool {
    let ctx_lower = ancestor_context.to_ascii_lowercase();
    if CAROUSEL_EXCLUSIONS.iter().any(|ex| ctx_lower.contains(ex)) {
        return false;
    }
    let norm = label.trim().to_lowercase();
    if norm.is_empty() {
        return false;
    }
    PAGINATION_TOKENS.iter().any(|tok| norm == *tok)
}

/// Extracts candidate next-page URLs from HTML while ignoring carousels and visited URLs.
#[must_use]
pub fn detect_pagination_links(
    html: &str,
    base_url: &str,
    visited: &HashSet<String>,
) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let Ok(base) = Url::parse(base_url) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut search_from = 0usize;
    while let Some(rel_idx) = lower[search_from..].find("<a") {
        let start = search_from + rel_idx;
        let next_byte = lower.as_bytes().get(start + 2).copied();
        if !matches!(next_byte, Some(b' ' | b'\t' | b'\n' | b'\r')) {
            search_from = start + 2;
            continue;
        }
        let Some(end_rel) = lower[start..].find("</a>") else {
            break;
        };
        let end = start + end_rel + 4;
        search_from = end;
        let snippet = &html[start..end];
        let mut ctx_start = start.saturating_sub(180);
        while ctx_start > 0 && !html.is_char_boundary(ctx_start) {
            ctx_start -= 1;
        }
        let raw_ctx = &html[ctx_start..start];
        let raw_lower = raw_ctx.to_ascii_lowercase();
        let after_closed_div = raw_lower
            .rfind("</div>")
            .map_or(0, |idx| idx + "</div>".len());
        let after_closed_section = raw_lower
            .rfind("</section>")
            .map_or(0, |idx| idx + "</section>".len());
        let trim_from = after_closed_div.max(after_closed_section);
        let ancestor_ctx = &raw_ctx[trim_from..];
        let ctx_lower = ancestor_ctx.to_ascii_lowercase();
        if CAROUSEL_EXCLUSIONS.iter().any(|ex| ctx_lower.contains(ex)) {
            continue;
        }
        let snippet_lower = snippet.to_ascii_lowercase();
        let is_rel_next =
            snippet_lower.contains("rel=\"next\"") || snippet_lower.contains("rel='next'");
        let text = strip_tags_simple(snippet);
        if !is_rel_next && !is_pagination_control(&text, ancestor_ctx) {
            continue;
        }
        if let Some(href) = extract_href_simple(snippet)
            && let Ok(resolved) = base.join(&href)
            && matches!(resolved.scheme(), "http" | "https")
        {
            let s = resolved.to_string();
            if !visited.contains(&s) && !found.contains(&s) {
                found.push(s);
            }
        }
    }
    found
}

fn strip_tags_simple(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn extract_href_simple(tag: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let idx = lower.find("href=")?;
    let rest = &tag[idx + 5..];
    let quote = rest.as_bytes().first().copied()?;
    if quote == b'"' || quote == b'\'' {
        let inner = &rest[1..];
        let end = inner.find(quote as char)?;
        Some(inner[..end].to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod pagination_tests {
    use super::*;

    #[test]
    fn detects_multilingual_pagination_and_excludes_carousels() {
        let html = r#"
        <div class="carousel"><a href="/slide-2">Next</a></div>
        <nav class="pagination">
          <a href="/page/2">Siguiente</a>
          <a href="/page/3" rel="next">3</a>
          <a href="/page/1">Next</a>
        </nav>"#;
        let mut visited = HashSet::new();
        visited.insert("https://example.com/page/1".to_string());
        let links = detect_pagination_links(html, "https://example.com/page/1", &visited);
        assert!(links.contains(&"https://example.com/page/2".to_string()));
        assert!(links.contains(&"https://example.com/page/3".to_string()));
        assert!(!links.contains(&"https://example.com/slide-2".to_string()));
        assert!(!links.contains(&"https://example.com/page/1".to_string()));
        assert!(is_pagination_control("次へ", "nav.pager"));
        assert!(is_pagination_control("अगला", "nav.pager"));
        assert!(!is_pagination_control(
            "Next",
            "div class=\"swiper-wrapper\""
        ));
    }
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
