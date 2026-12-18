#![forbid(unsafe_code)]
//! Openverse REST API search for Creative Commons images, audio, and SFX (`bs media`).

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use tokio::task::JoinSet;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{api_get, elapsed_ms, encode_param, error_to_diagnostic, fetch_json};

/// Media modality for Openverse queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    /// Creative Commons images.
    Image,
    /// Creative Commons audio & SFX.
    Audio,
    /// Both images and audio concurrently.
    #[default]
    All,
}

/// Query parameters for `bs media`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaQuery {
    /// Search keywords (e.g., `"cyberpunk neon"` or `"laser sfx"`).
    pub query: String,
    /// Image, audio, or both.
    #[serde(default)]
    pub kind: MediaKind,
    /// Optional CC license filter (e.g. `"cc0"`, `"by"`, `"by-sa"`).
    pub license: Option<String>,
    /// Optional Openverse category (e.g. `"sound_effect"`, `"music"`, `"photograph"`).
    pub category: Option<String>,
    /// Maximum items per modality.
    #[serde(default = "default_limit")]
    pub limit: usize,
}

const fn default_limit() -> usize {
    20
}

impl MediaQuery {
    /// Creates a new Openverse media search query.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            kind: MediaKind::All,
            license: None,
            category: None,
            limit: 20,
        }
    }
}

/// Normalized Creative Commons media item with attribution metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaItem {
    /// Openverse UUID.
    pub id: String,
    /// `"image"` or `"audio"`.
    pub media_type: String,
    /// Asset title.
    pub title: String,
    /// Direct asset URL.
    pub url: String,
    /// Thumbnail or waveform preview URL.
    pub thumbnail: Option<String>,
    /// Creator name.
    pub creator: Option<String>,
    /// License short code (e.g. `"cc0"`, `"by"`).
    pub license: String,
    /// License version (e.g. `"4.0"`).
    pub license_version: Option<String>,
    /// Upstream provider/source (e.g. `"flickr"`, `"freesound"`).
    pub source: Option<String>,
    /// Category (`"sound_effect"`, `"music"`, `"photograph"`, etc.).
    pub category: Option<String>,
    /// Attribution string ready for display.
    pub attribution: Option<String>,
    /// Image width in pixels.
    pub width: Option<u32>,
    /// Image height in pixels.
    pub height: Option<u32>,
    /// Audio duration in milliseconds.
    pub duration_ms: Option<u64>,
}

/// Searches Openverse REST API for Creative Commons images and/or audio/SFX.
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

    let mut set: JoinSet<(&'static str, SocialResult<Vec<MediaItem>>)> = JoinSet::new();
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
        set.spawn(async move { ("openverse_audio", fetch_openverse(&*f, &url, "audio").await) });
    }

    let mut items = Vec::new();
    let mut warnings = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((_name, Ok(batch))) => items.extend(batch),
            Ok((name, Err(err))) => warnings.push(error_to_diagnostic(name, err)),
            Err(err) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "openverse".to_string(),
                detail: err.to_string(),
            }),
        }
    }

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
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
}
