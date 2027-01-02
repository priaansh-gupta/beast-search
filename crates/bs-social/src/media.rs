#![forbid(unsafe_code)]
//! Zero-key Creative Commons and open-source media search (`bs media`):
//! Openverse, Wikimedia Commons, Internet Archive, Iconify (including Simple Icons,
//! Lucide, and Tabler collections), NASA Image/Video/Audio Library, Met Museum Open Access,
//! Art Institute of Chicago Open Access, and Poly Haven (CC0 HDRIs, textures, 3D models).
//!
//! Optional BYOK providers (Unsplash, Pexels, Pixabay, Freesound, Tenor, GIPHY, Sketchfab)
//! are strictly gated behind user-supplied environment variables (`required: false`) and are
//! never enabled by default or backed by hardcoded keys.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use bs_core::overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use bs_core::traits::{Fetcher, ImpersonateProfile};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::task::JoinSet;

use crate::session::SocialSessionConfig;
use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{
    api_get, elapsed_ms, encode_param, error_to_diagnostic, fetch_json, strip_html_tags,
    truncate_chars,
};

/// Overlay entry schema for user-defined `media.toml` / `media.json` (`[[sources]]`).
///
/// Accepts environment variable names only via `api_key_env` — never raw secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaOverlayEntry {
    /// Stable unique identifier (used for override and `disable` tombstones).
    pub id: String,
    /// Display name of the media provider.
    pub name: String,
    /// Public API or endpoint base URL.
    #[serde(default)]
    pub url: String,
    /// Optional modality tag (`"image"`, `"audio"`, `"video"`, `"icon"`, `"gif"`, `"model3d"`).
    #[serde(default)]
    pub kind: String,
    /// Optional environment variable name supplying an API key (never a raw secret).
    #[serde(default)]
    pub api_key_env: Option<String>,
}

impl OverlayEntry for MediaOverlayEntry {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        if self.url.trim().is_empty() {
            Vec::new()
        } else {
            vec![self.url.as_str()]
        }
    }

    fn api_key_env(&self) -> Option<&str> {
        self.api_key_env.as_deref()
    }
}

/// Loads `media.toml` / `media.json` from the active sources directory (fail-safe).
#[must_use]
pub fn load_media_overlay() -> LoadedOverlay<MediaOverlayEntry> {
    match resolve_sources_dir() {
        Some(dir) => load_media_overlay_from(&dir),
        None => LoadedOverlay {
            items: Vec::new(),
            disabled_ids: Vec::new(),
            diagnostics: Vec::new(),
        },
    }
}

/// Loads `media.toml` / `media.json` from an explicit directory (fail-safe).
#[must_use]
pub fn load_media_overlay_from(dir: &Path) -> LoadedOverlay<MediaOverlayEntry> {
    load_overlay_dir(dir, "media", "sources", Vec::new())
}

/// Media modality for `bs media` queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    /// Creative Commons images and artwork.
    Image,
    /// Creative Commons audio, music, and SFX.
    Audio,
    /// Open-access video (NASA, Wikimedia Commons, Internet Archive).
    Video,
    /// Open-source SVG icons (Iconify: Simple Icons, Lucide, Tabler, MDI, etc.).
    Icon,
    /// Animated GIFs and short loops.
    Gif,
    /// CC0 3D models, HDRIs, and textures (Poly Haven, Wikimedia 3D).
    Model3d,
    /// All applicable modalities concurrently.
    #[default]
    All,
}

/// Supported zero-key and optional BYOK media sources for `bs media`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaSource {
    /// Openverse REST API (CC images & audio/SFX, zero-key; unified hint: `openverse_audio`).
    Openverse,
    /// Wikimedia Commons MediaWiki API (images, GIFs, audio, video, 3D, zero-key).
    WikimediaCommons,
    /// Internet Archive advanced search API (audio, video, images, GIFs, SFX, zero-key).
    InternetArchive,
    /// Iconify API (`api.iconify.design`, 200k+ open-source SVG icons, zero-key).
    Iconify,
    /// NASA Image, Video, and Audio Library (`images-api.nasa.gov`, zero-key).
    Nasa,
    /// The Metropolitan Museum of Art Open Access API (CC0 artworks, zero-key).
    MetMuseum,
    /// Art Institute of Chicago Open Access API (public domain artworks + IIIF, zero-key).
    ArtInstitute,
    /// Poly Haven public JSON API (CC0 HDRIs, textures, and 3D models, zero-key).
    PolyHaven,
    /// Optional BYOK Unsplash API (`UNSPLASH_ACCESS_KEY`, `required: false`).
    Unsplash,
    /// Optional BYOK Pexels API (`PEXELS_API_KEY`, `required: false`).
    Pexels,
    /// Optional BYOK Pixabay API (`PIXABAY_API_KEY`, `required: false`).
    Pixabay,
    /// Optional BYOK Freesound API (`FREESOUND_API_KEY`, `required: false`; unified hint: `freesound_optional`).
    Freesound,
    /// Optional BYOK Tenor GIF API (`TENOR_API_KEY`, `required: false`).
    Tenor,
    /// Optional BYOK GIPHY API (`GIPHY_API_KEY`, `required: false`).
    Giphy,
    /// Optional BYOK Sketchfab 3D API (`SKETCHFAB_API_TOKEN`, `required: false`).
    Sketchfab,
}

/// Metadata for an optional BYOK media environment variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OptionalMediaEnvSpec {
    /// Media provider identifier.
    pub source: MediaSource,
    /// Environment variable name.
    pub env_var: &'static str,
    /// Always `false` — Beast Search never requires media API keys.
    pub required: bool,
}

const OPTIONAL_MEDIA_ENV_SPECS: &[OptionalMediaEnvSpec] = &[
    OptionalMediaEnvSpec {
        source: MediaSource::Unsplash,
        env_var: "UNSPLASH_ACCESS_KEY",
        required: false,
    },
    OptionalMediaEnvSpec {
        source: MediaSource::Pexels,
        env_var: "PEXELS_API_KEY",
        required: false,
    },
    OptionalMediaEnvSpec {
        source: MediaSource::Pixabay,
        env_var: "PIXABAY_API_KEY",
        required: false,
    },
    OptionalMediaEnvSpec {
        source: MediaSource::Freesound,
        env_var: "FREESOUND_API_KEY",
        required: false,
    },
    OptionalMediaEnvSpec {
        source: MediaSource::Tenor,
        env_var: "TENOR_API_KEY",
        required: false,
    },
    OptionalMediaEnvSpec {
        source: MediaSource::Giphy,
        env_var: "GIPHY_API_KEY",
        required: false,
    },
    OptionalMediaEnvSpec {
        source: MediaSource::Sketchfab,
        env_var: "SKETCHFAB_API_TOKEN",
        required: false,
    },
];

/// Unified audio/SFX source hint for zero-key Openverse Audio (`api.openverse.org/v1/audio/`).
pub const OPENVERSE_AUDIO_SOURCE_HINT: &str = "openverse_audio";

/// Unified audio/SFX source hint for optional BYOK Freesound API (`FREESOUND_API_KEY`, `required: false`).
pub const FREESOUND_OPTIONAL_SOURCE_HINT: &str = "freesound_optional";

/// Unified audio/SFX source hints shared between `bs media` and `bs music --kind sfx`.
pub const AUDIO_SFX_SOURCE_HINTS: &[(&str, &str)] = &[
    (
        OPENVERSE_AUDIO_SOURCE_HINT,
        "Zero-key Openverse Audio API (freesound, jamendo, wikimedia_audio; ~20 req/min anonymous).",
    ),
    (
        FREESOUND_OPTIONAL_SOURCE_HINT,
        "Optional Freesound API v2 search enabled only when FREESOUND_API_KEY is set (required: false).",
    ),
];

/// Returns unified audio/SFX source hints exposed by `bs media`.
#[must_use]
pub const fn audio_sfx_source_hints() -> &'static [(&'static str, &'static str)] {
    AUDIO_SFX_SOURCE_HINTS
}

/// Returns all optional BYOK media environment variables (`required: false`).
#[must_use]
pub const fn optional_media_env_vars() -> &'static [OptionalMediaEnvSpec] {
    OPTIONAL_MEDIA_ENV_SPECS
}

/// Normalizes common Creative Commons and open-source license labels into canonical short codes.
#[must_use]
pub fn normalize_media_license(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return "unknown".to_string();
    }
    let compact = trimmed.replace(['_', ' '], "-");
    if compact.starts_with("cc0") || compact.contains("public-domain") || compact == "pdm" {
        "cc0".to_string()
    } else if compact.starts_with("cc-by-nc-sa") || compact == "by-nc-sa" {
        "by-nc-sa".to_string()
    } else if compact.starts_with("cc-by-nc-nd") || compact == "by-nc-nd" {
        "by-nc-nd".to_string()
    } else if compact.starts_with("cc-by-nc") || compact == "by-nc" {
        "by-nc".to_string()
    } else if compact.starts_with("cc-by-nd") || compact == "by-nd" {
        "by-nd".to_string()
    } else if compact.starts_with("cc-by-sa") || compact == "by-sa" {
        "by-sa".to_string()
    } else if compact.starts_with("cc-by") || compact == "by" {
        "by".to_string()
    } else if compact.starts_with("apache-2") || compact == "apache" {
        "apache-2.0".to_string()
    } else {
        compact
    }
}

impl MediaSource {
    /// Default built-in zero-key media sources.
    ///
    /// Optional BYOK providers are intentionally excluded from defaults and only run
    /// when explicitly requested with a user-supplied environment variable.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::Openverse,
            Self::WikimediaCommons,
            Self::InternetArchive,
            Self::Iconify,
            Self::Nasa,
            Self::MetMuseum,
            Self::ArtInstitute,
            Self::PolyHaven,
        ]
    }

    /// Returns the optional BYOK environment variable name for this source, if any.
    #[must_use]
    pub fn optional_env_var(self) -> Option<&'static str> {
        OPTIONAL_MEDIA_ENV_SPECS
            .iter()
            .find(|spec| spec.source == self)
            .map(|spec| spec.env_var)
    }

    /// Returns `true` when this source works without any API key.
    #[must_use]
    pub fn is_zero_key(self) -> bool {
        self.optional_env_var().is_none()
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
    /// When `true`, strips URL and thumbnail fields from returned media items.
    #[serde(default)]
    pub text_only: bool,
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
            text_only: false,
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
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    /// Thumbnail or waveform preview URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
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
    if query.limit == 0 {
        return Ok(SocialSearchResponse {
            query: trimmed.to_string(),
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        });
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let started = Instant::now();
        let mut req = crate::util::public_html_get(trimmed);
        req.timeout_ms = 6_000;
        req.max_bytes = 512 * 1024;
        if let Ok(resp) = fetcher.fetch(req).await
            && resp.status < 400
            && !resp.body.is_empty()
        {
            let body = String::from_utf8_lossy(&resp.body);
            let ct_lower = resp.content_type.to_ascii_lowercase();
            let body_lower = body.to_ascii_lowercase();
            let looks_like_rss = ct_lower.contains("xml")
                || ct_lower.contains("rss")
                || ct_lower.contains("atom")
                || body_lower.contains("<rss")
                || body_lower.contains("<feed")
                || body_lower.contains("<item");
            if looks_like_rss {
                let episodes = crate::youtube::parse_podcast_rss(&body);
                if !episodes.is_empty() {
                    let items: Vec<MediaItem> = episodes
                        .into_iter()
                        .take(query.limit)
                        .enumerate()
                        .map(|(idx, ep)| {
                            let ep_url = ep.url.clone().unwrap_or_else(|| trimmed.to_string());
                            let mut attr_parts = Vec::new();
                            if let Some(summary) = ep.summary.as_deref()
                                && !summary.is_empty()
                            {
                                attr_parts.push(truncate_chars(summary, 200));
                            }
                            if !ep.transcript_urls.is_empty() {
                                let urls: Vec<&str> =
                                    ep.transcript_urls.iter().map(|(u, _)| u.as_str()).collect();
                                attr_parts.push(format!("transcript_urls: {}", urls.join(", ")));
                            }
                            MediaItem {
                                id: format!("rss:{idx}:{ep_url}"),
                                media_type: "podcast_episode".to_string(),
                                title: ep.title,
                                url: if query.text_only {
                                    String::new()
                                } else {
                                    ep_url
                                },
                                thumbnail: None,
                                creator: None,
                                license: "unknown".to_string(),
                                license_version: None,
                                source: Some("podcast_rss".to_string()),
                                category: Some("podcast".to_string()),
                                attribution: (!attr_parts.is_empty())
                                    .then(|| attr_parts.join(" | ")),
                                width: None,
                                height: None,
                                duration_ms: ep.duration.as_deref().and_then(parse_duration_ms),
                            }
                        })
                        .collect();
                    return Ok(SocialSearchResponse {
                        query: trimmed.to_string(),
                        items,
                        warnings: Vec::new(),
                        elapsed_ms: elapsed_ms(started),
                        demand: None,
                    });
                }
            }
            if ct_lower.contains("html")
                || body_lower.contains("<html")
                || body_lower.contains("<title")
                || body_lower.contains("og:")
            {
                let meta = extract_html_media_meta(&body);
                let title = meta
                    .og_title
                    .or(meta.title)
                    .unwrap_or_else(|| trimmed.to_string());
                let (media_type, resolved_url) = if let Some(audio) = meta.og_audio.clone() {
                    ("audio", audio)
                } else if let Some(video) = meta.og_video.clone() {
                    ("video", video)
                } else if let Some(rss) = meta.rss_url.clone() {
                    ("rss", rss)
                } else {
                    ("url", trimmed.to_string())
                };
                let mut attr_parts = Vec::new();
                if let Some(desc) = meta.description {
                    attr_parts.push(truncate_chars(&desc, 200));
                }
                if let Some(rss) = meta.rss_url {
                    attr_parts.push(format!("rss: {rss}"));
                }
                let item = MediaItem {
                    id: format!("url:{trimmed}"),
                    media_type: media_type.to_string(),
                    title,
                    url: if query.text_only {
                        String::new()
                    } else {
                        resolved_url
                    },
                    thumbnail: None,
                    creator: None,
                    license: "unknown".to_string(),
                    license_version: None,
                    source: Some("direct_url_meta".to_string()),
                    category: Some(media_type.to_string()),
                    attribution: (!attr_parts.is_empty()).then(|| attr_parts.join(" | ")),
                    width: None,
                    height: None,
                    duration_ms: None,
                };
                return Ok(SocialSearchResponse {
                    query: trimmed.to_string(),
                    items: vec![item],
                    warnings: Vec::new(),
                    elapsed_ms: elapsed_ms(started),
                    demand: None,
                });
            }
        }
        let lower = trimmed.to_ascii_lowercase();
        let path_no_q = lower.split(['?', '#']).next().unwrap_or(&lower);
        let hint = if path_no_q.ends_with(".mp3")
            || path_no_q.ends_with(".m4a")
            || path_no_q.ends_with(".ogg")
            || path_no_q.ends_with(".wav")
            || path_no_q.ends_with(".flac")
        {
            "direct audio URL detected; `bs media` performs keyword search across CC/open-access archives"
        } else if path_no_q.ends_with(".rss")
            || path_no_q.ends_with(".xml")
            || lower.contains("podcast")
            || lower.contains("feed")
        {
            "podcast/RSS feed URL detected; use `bs fetch` or RSS parsing instead of `bs media` keyword search"
        } else {
            "HTTP(S) URL passed to `bs media`; metadata fetch failed or returned no parseable HTML/RSS"
        };
        let media_type = if path_no_q.ends_with(".mp3")
            || path_no_q.ends_with(".m4a")
            || path_no_q.ends_with(".ogg")
            || path_no_q.ends_with(".wav")
            || path_no_q.ends_with(".flac")
        {
            "audio"
        } else if path_no_q.ends_with(".mp4") || path_no_q.ends_with(".webm") {
            "video"
        } else if path_no_q.ends_with(".rss") || path_no_q.ends_with(".xml") {
            "rss"
        } else {
            "url"
        };
        let item = MediaItem {
            id: format!("url:{trimmed}"),
            media_type: media_type.to_string(),
            title: trimmed.to_string(),
            url: if query.text_only {
                String::new()
            } else {
                trimmed.to_string()
            },
            thumbnail: None,
            creator: None,
            license: "unknown".to_string(),
            license_version: None,
            source: Some("direct_url".to_string()),
            category: Some(media_type.to_string()),
            attribution: Some(hint.to_string()),
            width: None,
            height: None,
            duration_ms: None,
        };
        return Ok(SocialSearchResponse {
            query: trimmed.to_string(),
            items: vec![item],
            warnings: vec![PlatformDiagnostic::SourceError {
                platform: "media".to_string(),
                detail: hint.to_string(),
            }],
            elapsed_ms: elapsed_ms(started),
            demand: None,
        });
    }
    let started = Instant::now();
    let page_size = query.limit.clamp(1, 50);
    let sources = if query.sources.is_empty() {
        MediaSource::defaults()
    } else {
        query.sources.clone()
    };

    let mut items = Vec::new();
    let mut warnings = Vec::new();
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
                            fetch_openverse(&*f, &url, "image", page_size).await,
                        )
                    });
                }
                if matches!(query.kind, MediaKind::Audio | MediaKind::All) {
                    let f = Arc::clone(&fetcher);
                    let url = build_openverse_url("audio", trimmed, &query, page_size);
                    set.spawn(async move {
                        (
                            "openverse_audio",
                            fetch_openverse(&*f, &url, "audio", page_size).await,
                        )
                    });
                }
            }
            MediaSource::WikimediaCommons => {
                if matches!(
                    query.kind,
                    MediaKind::Image
                        | MediaKind::Audio
                        | MediaKind::Video
                        | MediaKind::Gif
                        | MediaKind::Model3d
                        | MediaKind::All
                ) {
                    let f = Arc::clone(&fetcher);
                    let q = trimmed.to_string();
                    let kind = query.kind;
                    set.spawn(async move {
                        (
                            "wikimedia_commons",
                            fetch_wikimedia_commons(&*f, &q, kind, page_size).await,
                        )
                    });
                }
            }
            MediaSource::InternetArchive => {
                if matches!(
                    query.kind,
                    MediaKind::Image
                        | MediaKind::Audio
                        | MediaKind::Video
                        | MediaKind::Gif
                        | MediaKind::All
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
            MediaSource::Nasa => {
                if matches!(
                    query.kind,
                    MediaKind::Image | MediaKind::Video | MediaKind::Audio | MediaKind::All
                ) {
                    let f = Arc::clone(&fetcher);
                    let q = trimmed.to_string();
                    let kind = query.kind;
                    set.spawn(
                        async move { ("nasa", fetch_nasa_media(&*f, &q, kind, page_size).await) },
                    );
                }
            }
            MediaSource::MetMuseum => {
                if matches!(query.kind, MediaKind::Image | MediaKind::All) {
                    let f = Arc::clone(&fetcher);
                    let q = trimmed.to_string();
                    set.spawn(
                        async move { ("met_museum", fetch_met_museum(&*f, &q, page_size).await) },
                    );
                }
            }
            MediaSource::ArtInstitute => {
                if matches!(query.kind, MediaKind::Image | MediaKind::All) {
                    let f = Arc::clone(&fetcher);
                    let q = trimmed.to_string();
                    set.spawn(async move {
                        (
                            "art_institute",
                            fetch_art_institute(&*f, &q, page_size).await,
                        )
                    });
                }
            }
            MediaSource::PolyHaven => {
                if matches!(
                    query.kind,
                    MediaKind::Model3d | MediaKind::Image | MediaKind::All
                ) {
                    let f = Arc::clone(&fetcher);
                    let q = trimmed.to_string();
                    set.spawn(
                        async move { ("poly_haven", fetch_poly_haven(&*f, &q, page_size).await) },
                    );
                }
            }
            byok => {
                let env_name = byok.optional_env_var().unwrap_or("API_KEY");
                let platform = format!("{byok:?}").to_ascii_lowercase();
                if SocialSessionConfig::read_env(env_name).is_none() {
                    warnings.push(PlatformDiagnostic::AuthRequired {
                        platform,
                        hint: format!(
                            "optional BYOK source requires user-supplied {env_name} (required: false)"
                        ),
                    });
                } else {
                    warnings.push(PlatformDiagnostic::SourceError {
                        platform,
                        detail: format!(
                            "BYOK env {env_name} detected; configure custom provider fetch or use zero-key defaults"
                        ),
                    });
                }
            }
        }
    }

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

    items.truncate(page_size);

    if query.text_only {
        for item in &mut items {
            item.url.clear();
            item.thumbnail = None;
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

#[derive(Default)]
struct HtmlMediaMeta {
    og_title: Option<String>,
    title: Option<String>,
    description: Option<String>,
    og_audio: Option<String>,
    og_video: Option<String>,
    rss_url: Option<String>,
}

fn extract_html_attr(tag: &str, name: &str) -> Option<String> {
    let lower_tag = tag.to_ascii_lowercase();
    let lower_name = name.to_ascii_lowercase();
    let mut offset = 0usize;
    while let Some(pos) = lower_tag[offset..].find(&lower_name) {
        let abs = offset + pos;
        let prev_ok = abs == 0
            || tag.as_bytes()[abs - 1].is_ascii_whitespace()
            || tag.as_bytes()[abs - 1] == b'<';
        let after = abs + lower_name.len();
        if prev_ok {
            let rest = tag[after..].trim_start();
            if let Some(after_eq) = rest.strip_prefix('=') {
                let val_start = after_eq.trim_start();
                let (val, _) = if let Some(q) = val_start.strip_prefix('"') {
                    q.split_once('"')?
                } else if let Some(q) = val_start.strip_prefix('\'') {
                    q.split_once('\'')?
                } else {
                    let end = val_start
                        .find(|c: char| c.is_ascii_whitespace() || c == '>')
                        .unwrap_or(val_start.len());
                    (&val_start[..end], "")
                };
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
        offset = after;
    }
    None
}

fn extract_html_media_meta(html: &str) -> HtmlMediaMeta {
    let mut meta = HtmlMediaMeta::default();
    let lower = html.to_ascii_lowercase();
    if let Some(start) = lower.find("<title")
        && let Some(gt) = lower[start..].find('>')
    {
        let content_start = start + gt + 1;
        if let Some(end) = lower[content_start..].find("</title>") {
            let text = strip_html_tags(&html[content_start..content_start + end]);
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                meta.title = Some(trimmed.to_string());
            }
        }
    }
    let mut cursor = 0usize;
    while let Some(pos) = lower[cursor..].find("<meta") {
        let abs = cursor + pos;
        let Some(end) = lower[abs..].find('>') else {
            break;
        };
        let tag = &html[abs..abs + end + 1];
        let prop = extract_html_attr(tag, "property")
            .or_else(|| extract_html_attr(tag, "name"))
            .map(|s| s.to_ascii_lowercase());
        if let (Some(p), Some(content)) = (prop, extract_html_attr(tag, "content")) {
            match p.as_str() {
                "og:title" if meta.og_title.is_none() => meta.og_title = Some(content),
                "og:description" if meta.description.is_none() => meta.description = Some(content),
                "description" if meta.description.is_none() => meta.description = Some(content),
                "og:audio" if meta.og_audio.is_none() => meta.og_audio = Some(content),
                "og:video" if meta.og_video.is_none() => meta.og_video = Some(content),
                _ => {}
            }
        }
        cursor = abs + end + 1;
    }
    if meta.og_audio.is_none() {
        cursor = 0;
        while let Some(pos) = lower[cursor..].find("<audio") {
            let abs = cursor + pos;
            let Some(end) = lower[abs..].find('>') else {
                break;
            };
            let tag = &html[abs..abs + end + 1];
            if let Some(src) = extract_html_attr(tag, "src") {
                meta.og_audio = Some(src);
                break;
            }
            cursor = abs + end + 1;
        }
    }
    cursor = 0;
    while let Some(pos) = lower[cursor..].find("<link") {
        let abs = cursor + pos;
        let Some(end) = lower[abs..].find('>') else {
            break;
        };
        let tag = &html[abs..abs + end + 1];
        let rel = extract_html_attr(tag, "rel")
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let link_type = extract_html_attr(tag, "type")
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if rel.contains("alternate")
            && (link_type.contains("rss+xml") || link_type.contains("atom+xml"))
            && let Some(href) = extract_html_attr(tag, "href")
        {
            meta.rss_url = Some(href);
            break;
        }
        cursor = abs + end + 1;
    }
    meta
}

fn parse_duration_ms(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(secs) = trimmed.parse::<u64>() {
        return Some(secs.saturating_mul(1000));
    }
    let parts: Vec<u64> = trimmed
        .split(':')
        .map(|p| p.trim().parse::<u64>().ok())
        .collect::<Option<Vec<_>>>()?;
    let total_secs = match parts.as_slice() {
        [m, s] => m.saturating_mul(60).saturating_add(*s),
        [h, m, s] => h
            .saturating_mul(3600)
            .saturating_add(m.saturating_mul(60))
            .saturating_add(*s),
        _ => return None,
    };
    Some(total_secs.saturating_mul(1000))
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
    limit: usize,
) -> SocialResult<Vec<MediaItem>> {
    let resp: OpenverseResponse = fetch_json(fetcher, api_get(url), "openverse").await?;
    Ok(resp
        .results
        .into_iter()
        .take(limit)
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
    kind: MediaKind,
    limit: usize,
) -> SocialResult<Vec<MediaItem>> {
    let scoped_q = match kind {
        MediaKind::Gif => format!("{q} filetype:bitmap gif"),
        MediaKind::Model3d => format!("{q} (stl OR glb OR obj)"),
        MediaKind::Video => format!("{q} filetype:video"),
        MediaKind::Audio => format!("{q} filetype:audio"),
        _ => q.to_string(),
    };
    let url = format!(
        "https://commons.wikimedia.org/w/api.php?action=query&generator=search&gsrnamespace=6&gsrsearch={}&gsrlimit={limit}&prop=imageinfo&iiprop=url|size|mime|extmetadata&iiurlwidth=400&format=json",
        encode_param(&scoped_q)
    );
    let val: Value = fetch_json(fetcher, api_get(url), "wikimedia_commons").await?;
    let Some(pages) = val.pointer("/query/pages").and_then(Value::as_object) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for page in pages.values() {
        if out.len() >= limit {
            break;
        }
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
        let lower_title = title.to_ascii_lowercase();
        let media_type = if mime == "image/gif" || lower_title.ends_with(".gif") {
            "gif"
        } else if mime.starts_with("model/")
            || lower_title.ends_with(".stl")
            || lower_title.ends_with(".glb")
            || lower_title.ends_with(".obj")
        {
            "model3d"
        } else if mime.starts_with("audio/") {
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
        MediaKind::Gif => "mediatype:image AND format:\"Animated GIF\"",
        MediaKind::Audio => "mediatype:audio",
        MediaKind::Video => "mediatype:movies",
        MediaKind::Icon | MediaKind::Model3d | MediaKind::All => {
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
        .take(limit)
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
        .take(limit)
        .collect())
}

async fn fetch_nasa_media(
    fetcher: &dyn Fetcher,
    q: &str,
    kind: MediaKind,
    limit: usize,
) -> SocialResult<Vec<MediaItem>> {
    let media_param = match kind {
        MediaKind::Image => "&media_type=image",
        MediaKind::Video => "&media_type=video",
        MediaKind::Audio => "&media_type=audio",
        _ => "",
    };
    let url = format!(
        "https://images-api.nasa.gov/search?q={}{media_param}&page_size={limit}",
        encode_param(q)
    );
    let val: Value = fetch_json(fetcher, api_get(url), "nasa").await?;
    let Some(items) = val.pointer("/collection/items").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(items
        .iter()
        .filter_map(|entry| {
            let data = entry.get("data")?.as_array()?.first()?;
            let nasa_id = data.get("nasa_id")?.as_str()?.to_string();
            let title = data
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or(&nasa_id)
                .to_string();
            let media_type = data
                .get("media_type")
                .and_then(Value::as_str)
                .unwrap_or("image")
                .to_string();
            let creator = data
                .get("center")
                .and_then(Value::as_str)
                .map(str::to_string);
            let description = data
                .get("description")
                .and_then(Value::as_str)
                .map(|s| truncate_chars(&strip_html_tags(s), 200));
            let thumbnail = entry
                .get("links")
                .and_then(Value::as_array)
                .and_then(|links| links.first())
                .and_then(|l| l.get("href"))
                .and_then(Value::as_str)
                .map(str::to_string);
            Some(MediaItem {
                id: format!("nasa:{nasa_id}"),
                media_type,
                title,
                url: format!("https://images.nasa.gov/details/{nasa_id}"),
                thumbnail,
                creator,
                license: "public-domain".to_string(),
                license_version: None,
                source: Some("nasa".to_string()),
                category: Some("nasa_archive".to_string()),
                attribution: description,
                width: None,
                height: None,
                duration_ms: None,
            })
        })
        .take(limit)
        .collect())
}

async fn fetch_met_museum(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<MediaItem>> {
    let url = format!(
        "https://collectionapi.metmuseum.org/public/collection/v1.1/search?hasImages=true&isPublicDomain=true&q={}&limit={limit}",
        encode_param(q)
    );
    let req = api_get(url);
    let val: Value = fetch_json(fetcher, req, "met_museum").await?;
    let Some(ids) = val.get("objectIDs").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(ids
        .iter()
        .filter_map(Value::as_u64)
        .take(limit)
        .map(|id| MediaItem {
            id: format!("met:{id}"),
            media_type: "image".to_string(),
            title: format!("Met Museum Artwork #{id}"),
            url: format!("https://www.metmuseum.org/art/collection/search/{id}"),
            thumbnail: None,
            creator: None,
            license: "cc0".to_string(),
            license_version: Some("1.0".to_string()),
            source: Some("met_museum".to_string()),
            category: Some("open_access_art".to_string()),
            attribution: Some("The Metropolitan Museum of Art Open Access (CC0)".to_string()),
            width: None,
            height: None,
            duration_ms: None,
        })
        .collect())
}

async fn fetch_art_institute(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<MediaItem>> {
    let url = format!(
        "https://api.artic.edu/api/v1/artworks/search?q={}&query[term][is_public_domain]=true&fields=id,title,artist_title,image_id&limit={limit}",
        encode_param(q)
    );
    let mut req = api_get(url);
    req.impersonate = ImpersonateProfile::Chrome;
    req.headers.push((
        "AIC-User-Agent".to_string(),
        concat!(
            "beast-search/",
            env!("CARGO_PKG_VERSION"),
            " (social-client)"
        )
        .to_string(),
    ));
    let val: Value = fetch_json(fetcher, req, "art_institute").await?;
    let iiif = val
        .pointer("/config/iiif_url")
        .and_then(Value::as_str)
        .unwrap_or("https://www.artic.edu/iiif/2");
    let Some(rows) = val.get("data").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(rows
        .iter()
        .filter_map(|row| {
            let id = row.get("id")?.as_u64()?;
            let title = row
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("Untitled")
                .to_string();
            let creator = row
                .get("artist_title")
                .and_then(Value::as_str)
                .map(str::to_string);
            let thumbnail = row
                .get("image_id")
                .and_then(Value::as_str)
                .map(|img_id| format!("{iiif}/{img_id}/full/843,/0/default.jpg"));
            Some(MediaItem {
                id: format!("artic:{id}"),
                media_type: "image".to_string(),
                title,
                url: format!("https://www.artic.edu/artworks/{id}"),
                thumbnail,
                creator,
                license: "cc0".to_string(),
                license_version: Some("1.0".to_string()),
                source: Some("art_institute".to_string()),
                category: Some("open_access_art".to_string()),
                attribution: Some("Art Institute of Chicago Open Access (CC0)".to_string()),
                width: None,
                height: None,
                duration_ms: None,
            })
        })
        .take(limit)
        .collect())
}

async fn fetch_poly_haven(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<MediaItem>> {
    let url = "https://api.polyhaven.com/assets";
    let val: Value = fetch_json(fetcher, api_get(url), "poly_haven").await?;
    let Some(map) = val.as_object() else {
        return Ok(Vec::new());
    };
    let needle = q.trim().to_ascii_lowercase();
    let mut out = Vec::new();
    for (slug, meta) in map {
        if out.len() >= limit {
            break;
        }
        let name = meta
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(slug)
            .to_string();
        let categories: Vec<&str> = meta
            .get("categories")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let matches = slug.to_ascii_lowercase().contains(&needle)
            || name.to_ascii_lowercase().contains(&needle)
            || categories
                .iter()
                .any(|c| c.to_ascii_lowercase().contains(&needle));
        if !matches {
            continue;
        }
        let asset_type = meta.get("type").and_then(Value::as_u64).unwrap_or(0);
        let category = match asset_type {
            0 => "hdri",
            1 => "texture",
            _ => "model3d",
        };
        let thumb = meta
            .get("thumbnail_url")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| {
                format!("https://cdn.polyhaven.com/asset_img/thumbs/{slug}.png?width=256")
            });
        out.push(MediaItem {
            id: format!("polyhaven:{slug}"),
            media_type: "model3d".to_string(),
            title: name,
            url: format!("https://polyhaven.com/a/{slug}"),
            thumbnail: Some(thumb),
            creator: Some("Poly Haven".to_string()),
            license: "cc0".to_string(),
            license_version: Some("1.0".to_string()),
            source: Some("poly_haven".to_string()),
            category: Some(category.to_string()),
            attribution: Some("CC0 Public Domain via Poly Haven".to_string()),
            width: None,
            height: None,
            duration_ms: None,
        });
    }
    Ok(out)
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
        q.sources = vec![MediaSource::Openverse];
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

    #[tokio::test]
    async fn iconify_strictly_truncates_to_requested_limit() {
        let icons: Vec<String> = (0..32).map(|i| format!("\"mdi:icon-{i}\"")).collect();
        let body = format!(r#"{{"icons":[{}],"collections":{{}}}}"#, icons.join(","));
        let mock = Arc::new(MockFetcher::new().with_json("api.iconify.design/search", &body));

        let mut q = MediaQuery::new("search");
        q.sources = vec![MediaSource::Iconify];
        q.kind = MediaKind::Icon;
        q.limit = 3;
        let res = search_media(mock, q).await.expect("iconify limit");
        assert_eq!(res.items.len(), 3);
        assert_eq!(res.items[0].id, "mdi:icon-0");
        assert_eq!(res.items[2].id, "mdi:icon-2");
    }

    #[tokio::test]
    async fn zero_key_expanded_sources_nasa_museums_and_poly_haven() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "images-api.nasa.gov/search",
                    r#"{"collection":{"items":[{"data":[{"nasa_id":"PIA001","title":"Mars Dune","media_type":"image","center":"JPL","description":"Red dunes"}],"links":[{"href":"https://images-assets.nasa.gov/image/PIA001/PIA001~thumb.jpg"}]}]}}"#,
                )
                .with_json(
                    "collectionapi.metmuseum.org",
                    r#"{"objectIDs":[436535,436524]}"#,
                )
                .with_json(
                    "api.artic.edu/api/v1/artworks/search",
                    r#"{"config":{"iiif_url":"https://www.artic.edu/iiif/2"},"data":[{"id":27992,"title":"A Sunday on La Grande Jatte","artist_title":"Georges Seurat","image_id":"img-abc"}]}"#,
                )
                .with_json(
                    "api.polyhaven.com/assets",
                    r#"{"mars_sunset_hdri":{"name":"Mars Sunset","type":0,"categories":["outdoor","desert"]}}"#,
                ),
        );

        let mut q = MediaQuery::new("mars");
        q.sources = vec![
            MediaSource::Nasa,
            MediaSource::MetMuseum,
            MediaSource::ArtInstitute,
            MediaSource::PolyHaven,
        ];
        q.limit = 5;
        let res = search_media(mock.clone(), q)
            .await
            .expect("expanded zero-key");
        mock.assert_no_fallbacks();
        assert!(res.warnings.is_empty());
        assert!(
            res.items
                .iter()
                .any(|m| m.source.as_deref() == Some("nasa") && m.id == "nasa:PIA001")
        );
        assert!(
            res.items
                .iter()
                .any(|m| m.source.as_deref() == Some("met_museum") && m.license == "cc0")
        );
        assert!(res.items.iter().any(|m| {
            m.source.as_deref() == Some("art_institute")
                && m.thumbnail
                    .as_deref()
                    .is_some_and(|u| u.contains("img-abc"))
        }));
        assert!(
            res.items
                .iter()
                .any(|m| m.source.as_deref() == Some("poly_haven")
                    && m.category.as_deref() == Some("hdri"))
        );
    }

    #[tokio::test]
    async fn byok_sources_are_optional_and_never_in_defaults() {
        assert!(MediaSource::defaults().iter().all(|s| s.is_zero_key()));
        assert!(optional_media_env_vars().iter().all(|spec| !spec.required));

        let mock = Arc::new(MockFetcher::new());
        let mut q = MediaQuery::new("neon");
        q.sources = vec![MediaSource::Unsplash, MediaSource::Sketchfab];
        let res = search_media(mock, q).await.expect("byok warning");
        assert!(res.items.is_empty());
        assert_eq!(res.warnings.len(), 2);
        assert!(
            res.warnings
                .iter()
                .all(|w| matches!(w, PlatformDiagnostic::AuthRequired { .. }))
        );
    }

    #[test]
    fn unified_audio_sfx_source_hints_are_exposed() {
        let hints = audio_sfx_source_hints();
        assert!(
            hints
                .iter()
                .any(|(id, _)| *id == OPENVERSE_AUDIO_SOURCE_HINT)
        );
        assert!(
            hints
                .iter()
                .any(|(id, _)| *id == FREESOUND_OPTIONAL_SOURCE_HINT)
        );
    }

    #[test]
    fn normalize_media_license_maps_common_labels() {
        assert_eq!(normalize_media_license("CC0 1.0"), "cc0");
        assert_eq!(normalize_media_license("Public Domain Mark"), "cc0");
        assert_eq!(normalize_media_license("CC BY 4.0"), "by");
        assert_eq!(normalize_media_license("CC BY-SA 4.0"), "by-sa");
        assert_eq!(normalize_media_license("CC BY-NC 4.0"), "by-nc");
        assert_eq!(normalize_media_license("Apache 2.0"), "apache-2.0");
        assert_eq!(normalize_media_license("   "), "unknown");
    }

    #[tokio::test]
    async fn search_media_short_circuits_http_urls_without_museum_search() {
        struct ErrorFetcher;
        #[async_trait::async_trait]
        impl Fetcher for ErrorFetcher {
            async fn fetch(
                &self,
                req: bs_core::traits::FetchRequest,
            ) -> bs_core::Result<bs_core::traits::FetchResponse> {
                assert!(
                    req.url.starts_with("https://example.com/podcast/"),
                    "must only fetch the direct URL, not search archives: {}",
                    req.url
                );
                Err(bs_core::BeastError::HttpStatus(404))
            }
        }

        let res = search_media(
            Arc::new(ErrorFetcher),
            MediaQuery::new("https://example.com/podcast/david-episode.mp3"),
        )
        .await
        .expect("direct url returns structured item + warning");
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].media_type, "audio");
        assert_eq!(res.items[0].source.as_deref(), Some("direct_url"));
        assert!(!res.warnings.is_empty());
    }

    #[tokio::test]
    async fn search_media_parses_podcast_rss_from_direct_url() {
        let rss = r#"<?xml version="1.0" encoding="UTF-8"?>
        <rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:podcast="https://podcastindex.org/namespace/1.0">
            <channel>
                <title>Rust Radio</title>
                <item>
                    <title>Episode 42: Async Deep Dive</title>
                    <link>https://example.com/ep42</link>
                    <itunes:summary>Exploring futures and executors.</itunes:summary>
                    <itunes:duration>12:30</itunes:duration>
                    <podcast:transcript url="https://example.com/ep42.vtt" type="text/vtt" />
                </item>
            </channel>
        </rss>"#;
        let mock = Arc::new(MockFetcher::new().with_xml("https://example.com/feed.xml", rss));
        let res = search_media(mock, MediaQuery::new("https://example.com/feed.xml"))
            .await
            .expect("podcast rss parsed");
        assert!(res.warnings.is_empty());
        assert_eq!(res.items.len(), 1);
        let item = &res.items[0];
        assert_eq!(item.source.as_deref(), Some("podcast_rss"));
        assert_eq!(item.media_type, "podcast_episode");
        assert_eq!(item.title, "Episode 42: Async Deep Dive");
        assert_eq!(item.duration_ms, Some(750_000));
        assert!(
            item.attribution
                .as_deref()
                .is_some_and(|a| a.contains("https://example.com/ep42.vtt")),
            "expected transcript url in attribution: {:?}",
            item.attribution
        );
    }

    #[tokio::test]
    async fn search_media_extracts_html_metadata_from_direct_url() {
        let html = r#"<!doctype html><html><head>
            <title>Fallback Title</title>
            <meta property="og:title" content="OG Show Episode">
            <meta property="og:description" content="A great technical episode.">
            <meta property="og:audio" content="https://cdn.example.com/ep1.mp3">
            <link rel="alternate" type="application/rss+xml" href="https://example.com/podcast.rss">
        </head><body></body></html>"#;
        let mock = Arc::new(MockFetcher::new().with_html("https://example.com/show/ep1", html));
        let res = search_media(mock, MediaQuery::new("https://example.com/show/ep1"))
            .await
            .expect("html metadata extracted");
        assert!(res.warnings.is_empty());
        assert_eq!(res.items.len(), 1);
        let item = &res.items[0];
        assert_eq!(item.source.as_deref(), Some("direct_url_meta"));
        assert_eq!(item.media_type, "audio");
        assert_eq!(item.title, "OG Show Episode");
        assert_eq!(item.url, "https://cdn.example.com/ep1.mp3");
        assert!(
            item.attribution
                .as_deref()
                .is_some_and(|a| a.contains("A great technical episode.")
                    && a.contains("https://example.com/podcast.rss")),
            "unexpected attribution: {:?}",
            item.attribution
        );
    }
}
