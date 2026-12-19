#![forbid(unsafe_code)]
//! Zero-key Creative Commons and open-source media search (`bs media`):
//! Openverse, Wikimedia Commons, Internet Archive (audio/video/images/SFX),
//! and Iconify (200k+ open-source SVG icons).

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::task::JoinSet;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{
    api_get, elapsed_ms, encode_param, error_to_diagnostic, fetch_json, strip_html_tags,
    truncate_chars,
};

/// Media modality for `bs media` queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    /// Creative Commons images.
    Image,
    /// Creative Commons audio & SFX.
    Audio,
    /// Open-access video (Internet Archive).
    Video,
    /// Open-source SVG icons (Iconify).
    Icon,
    /// All applicable modalities concurrently.
    #[default]
    All,
}

/// Supported zero-key media sources for `bs media`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaSource {
    /// Openverse REST API (CC images & audio/SFX).
    Openverse,
    /// Wikimedia Commons MediaWiki API (CC images, audio, video).
    WikimediaCommons,
    /// Internet Archive advanced search API (audio, video, images, SFX).
    InternetArchive,
    /// Iconify API (`api.iconify.design`, 200k+ open-source SVG icons).
    Iconify,
}

impl MediaSource {
    /// Default built-in zero-key media sources.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::Openverse,
            Self::WikimediaCommons,
            Self::InternetArchive,
            Self::Iconify,
        ]
    }
}

/// Query parameters for `bs media`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaQuery {
    /// Search keywords (e.g., `"cyberpunk neon"` or `"laser sfx"`).
    pub query: String,
    /// Image, audio, video, icon, or all.
    #[serde(default)]
    pub kind: MediaKind,
    /// Sources to fan out to (defaults to all 4 built-in sources if empty).
    #[serde(default)]
    pub sources: Vec<MediaSource>,
    /// Optional CC license filter (e.g. `"cc0"`, `"by"`, `"by-sa"`).
    pub license: Option<String>,
    /// Optional Openverse category (e.g. `"sound_effect"`, `"music"`, `"photograph"`).
    pub category: Option<String>,
    /// Maximum items per source/modality.
    #[serde(default = "default_limit")]
    pub limit: usize,
}

const fn default_limit() -> usize {
    20
}

impl MediaQuery {
    /// Creates a new media search query across all default zero-key sources.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            kind: MediaKind::All,
            sources: MediaSource::defaults(),
            license: None,
            category: None,
            limit: 20,
        }
    }
}

/// Normalized Creative Commons / open-source media item with attribution metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaItem {
    /// Provider-local identifier.
    pub id: String,
    /// `"image"`, `"audio"`, `"video"`, or `"icon"`.
    pub media_type: String,
    /// Asset title.
    pub title: String,
    /// Direct asset URL.
    pub url: String,
    /// Thumbnail or waveform preview URL.
    pub thumbnail: Option<String>,
    /// Creator name.
    pub creator: Option<String>,
    /// License short code (e.g. `"cc0"`, `"by"`, `"open-source"`).
    pub license: String,
    /// License version (e.g. `"4.0"`).
    pub license_version: Option<String>,
    /// Upstream provider/source (e.g. `"flickr"`, `"freesound"`, `"wikimedia_commons"`, `"iconify"`).
    pub source: Option<String>,
    /// Category (`"sound_effect"`, `"music"`, `"photograph"`, `"svg_icon"`, etc.).
    pub category: Option<String>,
    /// Attribution string ready for display.
    pub attribution: Option<String>,
    /// Image width in pixels.
    pub width: Option<u32>,
    /// Image height in pixels.
    pub height: Option<u32>,
    /// Audio/video duration in milliseconds.
    pub duration_ms: Option<u64>,
}

/// Searches Openverse, Wikimedia Commons, Internet Archive, and Iconify concurrently.
pub async fn search_media(
    fetcher: Arc<dyn Fetcher>,
    query: MediaQuery,
) -> SocialResult<SocialSearchResponse<MediaItem>> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let page_size = query.limit.clamp(1, 50);
    let sources = if query.sources.is_empty() {
        MediaSource::defaults()
    } else {
        query.sources.clone()
    };

    let mut set: JoinSet<(&'static str, SocialResult<Vec<MediaItem>>)> = JoinSet::new();
    for src in sources {
        match src {
            MediaSource::Openverse => {
                if matches!(query.kind, MediaKind::Image | MediaKind::All) {
                    let f = Arc::clone(&fetcher);
                    let url = build_openverse_url("images", trimmed, &query, page_size);
                    set.spawn(async move {
                        (
                            "openverse_images",
                            fetch_openverse(&*f, &url, "image").await,
                        )
                    });
                }
                if matches!(query.kind, MediaKind::Audio | MediaKind::All) {
                    let f = Arc::clone(&fetcher);
                    let url = build_openverse_url("audio", trimmed, &query, page_size);
                    set.spawn(async move {
                        ("openverse_audio", fetch_openverse(&*f, &url, "audio").await)
                    });
                }
            }
            MediaSource::WikimediaCommons => {
                if matches!(
                    query.kind,
                    MediaKind::Image | MediaKind::Audio | MediaKind::Video | MediaKind::All
                ) {
                    let f = Arc::clone(&fetcher);
                    let q = trimmed.to_string();
                    set.spawn(async move {
                        (
                            "wikimedia_commons",
                            fetch_wikimedia_commons(&*f, &q, page_size).await,
                        )
                    });
                }
            }
            MediaSource::InternetArchive => {
                if matches!(
                    query.kind,
                    MediaKind::Image | MediaKind::Audio | MediaKind::Video | MediaKind::All
                ) {
                    let f = Arc::clone(&fetcher);
                    let q = trimmed.to_string();
                    let kind = query.kind;
                    set.spawn(async move {
                        (
                            "internet_archive",
                            fetch_internet_archive_media(&*f, &q, kind, page_size).await,
                        )
                    });
                }
            }
            MediaSource::Iconify => {
                if matches!(query.kind, MediaKind::Icon | MediaKind::All) {
                    let f = Arc::clone(&fetcher);
                    let q = trimmed.to_string();
                    set.spawn(async move { ("iconify", fetch_iconify(&*f, &q, page_size).await) });
                }
            }
        }
    }

    let mut items = Vec::new();
    let mut warnings = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((_name, Ok(batch))) => items.extend(batch),
            Ok((name, Err(err))) => warnings.push(error_to_diagnostic(name, err)),
            Err(err) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "media".to_string(),
                detail: err.to_string(),
            }),
        }
    }

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

fn build_openverse_url(endpoint: &str, q: &str, query: &MediaQuery, page_size: usize) -> String {
    let mut url = format!(
        "https://api.openverse.org/v1/{endpoint}/?q={}&page_size={page_size}",
        encode_param(q)
    );
    if let Some(lic) = query
        .license
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        url.push_str("&license=");
        url.push_str(&encode_param(lic));
    }
    if let Some(cat) = query
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        url.push_str("&category=");
        url.push_str(&encode_param(cat));
    }
    url
}

#[derive(Deserialize)]
struct OpenverseResponse {
    results: Vec<OpenverseRecord>,
}

#[derive(Deserialize)]
struct OpenverseRecord {
    id: String,
    title: Option<String>,
    url: String,
    thumbnail: Option<String>,
    creator: Option<String>,
    license: Option<String>,
    license_version: Option<String>,
    source: Option<String>,
    category: Option<String>,
    attribution: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    duration: Option<u64>,
}

async fn fetch_openverse(
    fetcher: &dyn Fetcher,
    url: &str,
    media_type: &str,
) -> SocialResult<Vec<MediaItem>> {
    let resp: OpenverseResponse = fetch_json(fetcher, api_get(url), "openverse").await?;
    Ok(resp
        .results
        .into_iter()
        .map(|r| MediaItem {
            id: r.id,
            media_type: media_type.to_string(),
            title: r.title.unwrap_or_else(|| "Untitled".to_string()),
            url: r.url,
            thumbnail: r.thumbnail,
            creator: r.creator,
            license: r.license.unwrap_or_else(|| "unknown".to_string()),
            license_version: r.license_version,
            source: r.source,
            category: r.category,
            attribution: r.attribution,
            width: r.width,
            height: r.height,
            duration_ms: r.duration,
        })
        .collect())
}

async fn fetch_wikimedia_commons(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<MediaItem>> {
    let url = format!(
        "https://commons.wikimedia.org/w/api.php?action=query&generator=search&gsrnamespace=6&gsrsearch={}&gsrlimit={limit}&prop=imageinfo&iiprop=url|size|mime|extmetadata&iiurlwidth=400&format=json",
        encode_param(q)
    );
    let val: Value = fetch_json(fetcher, api_get(url), "wikimedia_commons").await?;
    let Some(pages) = val.pointer("/query/pages").and_then(Value::as_object) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for page in pages.values() {
        let Some(title) = page.get("title").and_then(Value::as_str) else {
            continue;
        };
        let Some(info) = page
            .get("imageinfo")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
        else {
            continue;
        };
        let Some(file_url) = info.get("url").and_then(Value::as_str) else {
            continue;
        };
        let mime = info.get("mime").and_then(Value::as_str).unwrap_or("");
        let media_type = if mime.starts_with("audio/") {
            "audio"
        } else if mime.starts_with("video/") {
            "video"
        } else {
            "image"
        };
        let ext = info.get("extmetadata");
        let creator = ext
            .and_then(|e| e.pointer("/Artist/value"))
            .and_then(Value::as_str)
            .map(|s| truncate_chars(&strip_html_tags(s), 120));
        let license = ext
            .and_then(|e| e.pointer("/LicenseShortName/value"))
            .and_then(Value::as_str)
            .unwrap_or("CC / Wikimedia")
            .to_string();
        let page_id = page
            .get("pageid")
            .map(|v| v.to_string())
            .unwrap_or_else(|| title.to_string());
        out.push(MediaItem {
            id: format!("commons:{page_id}"),
            media_type: media_type.to_string(),
            title: title.strip_prefix("File:").unwrap_or(title).to_string(),
            url: file_url.to_string(),
            thumbnail: info
                .get("thumburl")
                .and_then(Value::as_str)
                .map(str::to_string),
            creator,
            license,
            license_version: None,
            source: Some("wikimedia_commons".to_string()),
            category: (!mime.is_empty()).then(|| mime.to_string()),
            attribution: None,
            width: info
                .get("width")
                .and_then(Value::as_u64)
                .and_then(|w| u32::try_from(w).ok()),
            height: info
                .get("height")
                .and_then(Value::as_u64)
                .and_then(|h| u32::try_from(h).ok()),
            duration_ms: None,
        });
    }
    Ok(out)
}

async fn fetch_internet_archive_media(
    fetcher: &dyn Fetcher,
    q: &str,
    kind: MediaKind,
    limit: usize,
) -> SocialResult<Vec<MediaItem>> {
    let media_filter = match kind {
        MediaKind::Image => "mediatype:image",
        MediaKind::Audio => "mediatype:audio",
        MediaKind::Video => "mediatype:movies",
        MediaKind::Icon | MediaKind::All => {
            "(mediatype:audio OR mediatype:movies OR mediatype:image)"
        }
    };
    let encoded_q = encode_param(&format!("({q}) AND {media_filter}"));
    let url = format!(
        "https://archive.org/advancedsearch.php?q={encoded_q}&fl[]=identifier,title,creator,mediatype,description,licenseurl&rows={limit}&output=json"
    );
    let val: Value = fetch_json(fetcher, api_get(url), "internet_archive").await?;
    let Some(docs) = val.pointer("/response/docs").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(docs
        .iter()
        .filter_map(|d| {
            let identifier = d.get("identifier").and_then(Value::as_str)?.to_string();
            let raw_type = d
                .get("mediatype")
                .and_then(Value::as_str)
                .unwrap_or("audio");
            let media_type = match raw_type {
                "movies" | "video" => "video",
                "image" => "image",
                _ => "audio",
            };
            let title = d
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or(&identifier)
                .to_string();
            let creator = d.get("creator").and_then(|v| {
                v.as_str()
                    .map(str::to_string)
                    .or_else(|| v.as_array()?.first()?.as_str().map(str::to_string))
            });
            let license = d
                .get("licenseurl")
                .and_then(Value::as_str)
                .unwrap_or("internet-archive-open")
                .to_string();
            let desc = d
                .get("description")
                .and_then(|v| v.as_str().or_else(|| v.as_array()?.first()?.as_str()))
                .unwrap_or("");
            Some(MediaItem {
                id: format!("ia:{identifier}"),
                media_type: media_type.to_string(),
                title,
                url: format!("https://archive.org/details/{identifier}"),
                thumbnail: Some(format!("https://archive.org/services/img/{identifier}")),
                creator,
                license,
                license_version: None,
                source: Some("internet_archive".to_string()),
                category: Some(raw_type.to_string()),
                attribution: (!desc.is_empty())
                    .then(|| truncate_chars(&strip_html_tags(desc), 200)),
                width: None,
                height: None,
                duration_ms: None,
            })
        })
        .collect())
}

async fn fetch_iconify(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<MediaItem>> {
    let url = format!(
        "https://api.iconify.design/search?query={}&limit={limit}",
        encode_param(q)
    );
    let val: Value = fetch_json(fetcher, api_get(url), "iconify").await?;
    let Some(icons) = val.get("icons").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let collections = val.get("collections").and_then(Value::as_object);
    Ok(icons
        .iter()
        .filter_map(|v| {
            let full = v.as_str()?;
            let (prefix, name) = full.split_once(':')?;
            let col_meta = collections.and_then(|c| c.get(prefix));
            let license = col_meta
                .and_then(|m| m.pointer("/license/spdx"))
                .or_else(|| col_meta.and_then(|m| m.pointer("/license/title")))
                .and_then(Value::as_str)
                .unwrap_or("open-source")
                .to_string();
            let creator = col_meta
                .and_then(|m| m.pointer("/author/name"))
                .and_then(Value::as_str)
                .map(str::to_string);
            let svg_url = format!("https://api.iconify.design/{prefix}/{name}.svg");
            Some(MediaItem {
                id: full.to_string(),
                media_type: "icon".to_string(),
                title: name.to_string(),
                url: svg_url.clone(),
                thumbnail: Some(svg_url),
                creator,
                license,
                license_version: None,
                source: Some("iconify".to_string()),
                category: Some(format!("svg_icon:{prefix}")),
                attribution: None,
                width: None,
                height: None,
                duration_ms: None,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn openverse_fetches_images_and_audio_sfx() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "api.openverse.org/v1/images/",
                    r#"{"results":[{"id":"img-1","title":"Sunset","url":"https://img.example/1.jpg","thumbnail":"https://img.example/t.jpg","creator":"Alice","license":"by","license_version":"4.0","source":"flickr","width":1920,"height":1080}]}"#,
                )
                .with_json(
                    "api.openverse.org/v1/audio/",
                    r#"{"results":[{"id":"aud-1","title":"Laser Zap","url":"https://aud.example/1.ogg","creator":"Bob","license":"cc0","source":"freesound","category":"sound_effect","duration":1250}]}"#,
                ),
        );

        let mut q = MediaQuery::new("laser");
        q.license = Some("cc0".to_string());
        let res = search_media(mock.clone(), q).await.expect("media");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 2);
        assert!(
            res.items
                .iter()
                .any(|m| m.media_type == "image" && m.width == Some(1920))
        );
        assert!(
            res.items
                .iter()
                .any(|m| m.media_type == "audio" && m.category.as_deref() == Some("sound_effect"))
        );
    }

    #[tokio::test]
    async fn expanded_media_queries_commons_archive_and_iconify() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "commons.wikimedia.org/w/api.php",
                    r#"{"query":{"pages":{"123":{"pageid":123,"title":"File:Rust_Crab.png","imageinfo":[{"url":"https://upload.wikimedia.org/rust.png","thumburl":"https://upload.wikimedia.org/thumb/rust.png","mime":"image/png","width":800,"height":600,"extmetadata":{"Artist":{"value":"Ferris"},"LicenseShortName":{"value":"CC BY-SA 4.0"}}}]}}}}"#,
                )
                .with_json(
                    "archive.org/advancedsearch.php",
                    r#"{"response":{"docs":[{"identifier":"synth-sfx-1","title":"Retro Synth SFX","creator":"SynthLab","mediatype":"audio","description":"8-bit zap"}]}}"#,
                )
                .with_json(
                    "api.iconify.design/search",
                    r#"{"icons":["mdi:rocket-launch"],"collections":{"mdi":{"author":{"name":"Pictogrammers"},"license":{"spdx":"Apache-2.0"}}}}"#,
                ),
        );

        let mut q = MediaQuery::new("rocket");
        q.sources = vec![
            MediaSource::WikimediaCommons,
            MediaSource::InternetArchive,
            MediaSource::Iconify,
        ];
        let res = search_media(mock.clone(), q).await.expect("expanded media");
        mock.assert_no_fallbacks();
        assert!(res.warnings.is_empty());
        assert_eq!(res.items.len(), 3);
        assert!(
            res.items
                .iter()
                .any(|m| m.source.as_deref() == Some("wikimedia_commons") && m.width == Some(800))
        );
        assert!(
            res.items
                .iter()
                .any(|m| m.source.as_deref() == Some("internet_archive") && m.media_type == "audio")
        );
        assert!(res.items.iter().any(|m| {
            m.source.as_deref() == Some("iconify")
                && m.url == "https://api.iconify.design/mdi/rocket-launch.svg"
                && m.license == "Apache-2.0"
        }));
    }
}
