#![forbid(unsafe_code)]
//! YouTube zero-API-key `ytInitialData` search, channel RSS watcher, trend velocity, and `--transcript` quotes.

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{
    api_get, decode_xml_entities, elapsed_ms, encode_param, extract_attr, extract_blocks,
    fetch_text, parse_feed_entries, public_html_get,
};

/// Normalized YouTube video search hit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YouTubeVideo {
    /// 11-character YouTube video ID.
    pub video_id: String,
    /// Video title.
    pub title: String,
    /// Channel display name.
    pub channel: String,
    /// Channel ID if available.
    pub channel_id: Option<String>,
    /// Canonical watch URL.
    pub url: String,
    /// Raw view count string (e.g. `"124K views"`).
    pub views_text: Option<String>,
    /// Parsed numeric view count estimate.
    pub view_count: Option<u64>,
    /// Relative published time string (e.g. `"2 days ago"`).
    pub published_text: Option<String>,
    /// Duration string (e.g. `"12:34"`).
    pub duration_text: Option<String>,
    /// Estimated views-per-hour trend velocity.
    pub trend_velocity: Option<f64>,
}

/// Single timed caption segment from a YouTube transcript.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptSegment {
    /// Start offset in seconds.
    pub start_secs: f64,
    /// Segment duration in seconds.
    pub duration_secs: f64,
    /// Decoded caption text.
    pub text: String,
}

/// Timestamped quote match inside a video transcript.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimestampQuote {
    /// Start offset in seconds.
    pub start_secs: f64,
    /// Formatted `HH:MM:SS` or `MM:SS` timestamp.
    pub timestamp: String,
    /// Matching caption text.
    pub text: String,
    /// Direct YouTube URL jumping to `&t=...s`.
    pub url: String,
}

/// Full transcript extraction result for `--transcript`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YouTubeTranscript {
    /// Video ID.
    pub video_id: String,
    /// Selected caption language code.
    pub language: String,
    /// Ordered caption segments.
    pub segments: Vec<TranscriptSegment>,
    /// Matching timestamped quotes if a quote query was supplied.
    pub quotes: Vec<TimestampQuote>,
    /// Non-fatal diagnostic warnings (e.g. empty 200 OK timedtext response).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Zero-key YouTube `oEmbed` metadata fallback.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct YouTubeOEmbed {
    /// Video title from `oEmbed`.
    pub title: Option<String>,
    /// Channel / author display name.
    pub author_name: Option<String>,
    /// Channel / author URL.
    pub author_url: Option<String>,
    /// Video thumbnail URL.
    pub thumbnail_url: Option<String>,
}

/// Timestamped chapter parsed from a video's `shortDescription` or player markers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoChapter {
    /// Chapter start offset in seconds.
    pub start_secs: u64,
    /// Formatted `HH:MM:SS` or `MM:SS` timestamp.
    pub timestamp: String,
    /// Chapter title text.
    pub title: String,
}

/// Most-replayed heat-map marker extracted from `heatMarkerRenderer` entries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeatMarker {
    /// Start offset in milliseconds.
    pub start_millis: u64,
    /// Segment duration in milliseconds.
    pub duration_millis: u64,
    /// Normalized replay intensity score (`0.0..=1.0`).
    pub intensity_score: f64,
}

/// Explicit playback/caption gating flags detected from `ytInitialPlayerResponse`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerGateFlags {
    /// `true` when playback or transcript access is gated by login, age-check, or bot challenge.
    pub auth_or_challenge_gated: bool,
    /// `true` when a caption/timedtext response appears PO-token-gated.
    pub potoken_required: bool,
    /// Human-readable gating reason if detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Extracts YouTube video chapters from `macroMarkersListItemRenderer` / `chapterRenderer`
/// nodes in `ytInitialData` or falls back to `videoDetails.shortDescription` timestamps.
#[must_use]
pub fn parse_youtube_chapters(player_or_data: &Value) -> Vec<VideoChapter> {
    let mut chapters = Vec::new();
    collect_youtube_chapters(player_or_data, &mut chapters);
    if !chapters.is_empty() {
        chapters.sort_by_key(|c| c.start_secs);
        chapters.dedup_by(|a, b| a.start_secs == b.start_secs && a.title == b.title);
        return chapters;
    }
    player_or_data
        .pointer("/videoDetails/shortDescription")
        .and_then(Value::as_str)
        .map(parse_description_chapters)
        .unwrap_or_default()
}

fn collect_youtube_chapters(val: &Value, out: &mut Vec<VideoChapter>) {
    match val {
        Value::Object(map) => {
            if let Some(item) = map.get("macroMarkersListItemRenderer")
                && let Some(ch) = parse_macro_marker_chapter(item)
            {
                out.push(ch);
            }
            if let Some(ch_obj) = map.get("chapterRenderer")
                && let Some(ch) = parse_chapter_renderer(ch_obj)
            {
                out.push(ch);
            }
            for v in map.values() {
                collect_youtube_chapters(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_youtube_chapters(v, out);
            }
        }
        _ => {}
    }
}

fn parse_macro_marker_chapter(item: &Value) -> Option<VideoChapter> {
    let title = item.get("title").and_then(extract_runs_text)?;
    let ts_text = item.get("timeDescription").and_then(extract_runs_text);
    let start_secs = item
        .pointer("/onTap/watchEndpoint/startTimeSeconds")
        .and_then(parse_json_u64)
        .or_else(|| ts_text.as_deref().and_then(parse_timestamp_token))?;
    Some(VideoChapter {
        start_secs,
        timestamp: format_timestamp(start_secs),
        title,
    })
}

fn parse_chapter_renderer(item: &Value) -> Option<VideoChapter> {
    let title = item.get("title").and_then(extract_runs_text)?;
    let millis = item.get("timeRangeStartMillis").and_then(parse_json_u64)?;
    let start_secs = millis / 1_000;
    Some(VideoChapter {
        start_secs,
        timestamp: format_timestamp(start_secs),
        title,
    })
}

/// Extracts normalized "Most Replayed" heat-map markers from `heatMarkerRenderer` nodes.
#[must_use]
pub fn parse_heat_markers(player_or_data: &Value) -> Vec<HeatMarker> {
    let mut markers = Vec::new();
    collect_heat_markers(player_or_data, &mut markers);
    markers.sort_by_key(|m| m.start_millis);
    markers
}

fn collect_heat_markers(val: &Value, out: &mut Vec<HeatMarker>) {
    match val {
        Value::Object(map) => {
            if let Some(hm) = map.get("heatMarkerRenderer")
                && let Some(start_millis) = hm.get("timeRangeStartMillis").and_then(parse_json_u64)
            {
                let duration_millis = hm
                    .get("markerDurationMillis")
                    .and_then(parse_json_u64)
                    .unwrap_or(0);
                let intensity_score = hm
                    .get("heatMarkerIntensityScoreNormalized")
                    .and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse::<f64>().ok()))
                    .unwrap_or(0.0);
                out.push(HeatMarker {
                    start_millis,
                    duration_millis,
                    intensity_score,
                });
            }
            for v in map.values() {
                collect_heat_markers(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_heat_markers(v, out);
            }
        }
        _ => {}
    }
}

fn parse_json_u64(v: &Value) -> Option<u64> {
    v.as_u64()
        .or_else(|| v.as_str()?.trim().parse::<u64>().ok())
}

/// Detects authentication, bot-challenge, and PO-token gating flags from a parsed
/// `ytInitialPlayerResponse` payload and whether the timedtext body was empty.
#[must_use]
pub fn detect_player_gating(player: &Value, caption_body_empty: bool) -> PlayerGateFlags {
    let status = player
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str)
        .unwrap_or("");
    let reason = player
        .pointer("/playabilityStatus/reason")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let reason_lower = reason.as_deref().unwrap_or("").to_ascii_lowercase();

    let status_gated = matches!(
        status.to_ascii_uppercase().as_str(),
        "LOGIN_REQUIRED" | "AGE_VERIFICATION_REQUIRED" | "CONTENT_CHECK_REQUIRED"
    );
    let reason_gated = reason_lower.contains("sign in to confirm")
        || reason_lower.contains("not a bot")
        || reason_lower.contains("captcha")
        || reason_lower.contains("members-only")
        || reason_lower.contains("confirm your age");
    let auth_or_challenge_gated = status_gated || reason_gated;

    let tracks = parse_caption_tracks(player);
    let has_pot_hint = tracks.iter().any(|t| {
        let lower = t.base_url.to_ascii_lowercase();
        lower.contains("pot=") || lower.contains("po_token=")
    });
    let potoken_required = caption_body_empty || (has_pot_hint && auth_or_challenge_gated);

    PlayerGateFlags {
        auth_or_challenge_gated,
        potoken_required,
        reason,
    }
}

/// Structured metadata extracted from `ytInitialPlayerResponse.videoDetails`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct YouTubeVideoDetails {
    /// 11-character YouTube video ID.
    pub video_id: String,
    /// Video title if present.
    pub title: Option<String>,
    /// Channel / author name if present.
    pub author: Option<String>,
    /// Video description text (`shortDescription`).
    pub short_description: Option<String>,
    /// Video duration in seconds (`lengthSeconds`).
    pub length_seconds: Option<u64>,
    /// Keywords/tags listed on the video.
    pub keywords: Vec<String>,
    /// Chapters parsed from timestamp lines in `shortDescription`.
    pub chapters: Vec<VideoChapter>,
}

/// Normalized YouTube community post extracted from `/post/<id>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct YouTubePost {
    /// Community post ID.
    pub post_id: String,
    /// Canonical community post URL.
    pub url: String,
    /// Author / channel display name.
    pub author: String,
    /// Author channel ID if available.
    pub author_channel_id: Option<String>,
    /// Post text content.
    pub text: String,
    /// Relative published time string (e.g. `"3 days ago"`).
    pub published_text: Option<String>,
    /// Vote or like count text if present.
    pub vote_count_text: Option<String>,
    /// Summary of attached poll, image, or video if present.
    pub attachment_summary: Option<String>,
}

/// Fetches and parses a YouTube community post page (`/post/<id>`) without an API key.
pub async fn fetch_community_post(
    fetcher: Arc<dyn Fetcher>,
    input: &str,
) -> SocialResult<SocialSearchResponse<YouTubePost>> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let post_id = extract_post_id(trimmed).ok_or_else(|| {
        SocialError::InvalidInput(
            "expected YouTube community post URL containing /post/<id>".to_string(),
        )
    })?;
    let started = Instant::now();
    let url = format!("https://www.youtube.com/post/{post_id}");
    let html = match fetch_text(&*fetcher, public_html_get(url), "youtube_post").await {
        Ok(html) => html,
        Err(SocialError::Fetch(bs_core::BeastError::HttpStatus(404))) => {
            return Ok(SocialSearchResponse {
                query: post_id,
                items: Vec::new(),
                warnings: vec![PlatformDiagnostic::SourceError {
                    platform: "youtube_post".to_string(),
                    detail: "YouTube community post returned HTTP 404 (not found or deleted)"
                        .to_string(),
                }],
                elapsed_ms: elapsed_ms(started),
                demand: None,
            });
        }
        Err(err) => return Err(err),
    };
    let json = extract_embedded_json(&html, "ytInitialData").ok_or_else(|| {
        SocialError::SchemaChanged {
            platform: "youtube_post".to_string(),
            detail: "ytInitialData JSON payload not found in community post HTML".to_string(),
        }
    })?;

    let mut posts = Vec::new();
    collect_post_renderers(&json, &post_id, &mut posts);

    let mut warnings = Vec::new();
    if posts.is_empty() {
        warnings.push(PlatformDiagnostic::SourceError {
            platform: "youtube_post".to_string(),
            detail: format!(
                "No backstagePostRenderer found in ytInitialData for community post {post_id}"
            ),
        });
    }

    Ok(SocialSearchResponse {
        query: post_id,
        items: posts,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

/// Searches YouTube without an API key by parsing `ytInitialData` from the search HTML.
pub async fn search_youtube(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> SocialResult<SocialSearchResponse<YouTubeVideo>> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    if limit == 0 {
        return Ok(SocialSearchResponse {
            query: trimmed.to_string(),
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        });
    }
    let started = Instant::now();
    let url = format!(
        "https://www.youtube.com/results?search_query={}",
        encode_param(trimmed)
    );
    let html = fetch_text(&*fetcher, public_html_get(url), "youtube").await?;
    let json = extract_embedded_json(&html, "ytInitialData").ok_or_else(|| {
        SocialError::SchemaChanged {
            platform: "youtube".to_string(),
            detail: "ytInitialData JSON payload not found in search HTML".to_string(),
        }
    })?;

    let mut videos = Vec::new();
    collect_video_renderers(&json, &mut videos, limit);

    let mut warnings = Vec::new();
    if videos.is_empty() {
        warnings.push(PlatformDiagnostic::SourceError {
            platform: "youtube".to_string(),
            detail: format!("no videoRenderer items found in ytInitialData for query '{trimmed}'"),
        });
    }

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items: videos,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

/// Watches a YouTube channel's public Atom RSS feed (`feeds/videos.xml?channel_id=...`).
pub async fn watch_channel_rss(
    fetcher: Arc<dyn Fetcher>,
    channel_id: &str,
    limit: usize,
) -> SocialResult<Vec<YouTubeVideo>> {
    let clean_id = channel_id.trim();
    if clean_id.is_empty() {
        return Err(SocialError::InvalidInput("empty channel_id".to_string()));
    }
    if limit == 0 {
        return Ok(Vec::new());
    }
    let url = format!(
        "https://www.youtube.com/feeds/videos.xml?channel_id={}",
        encode_param(clean_id)
    );
    let xml = fetch_text(&*fetcher, api_get(url), "youtube_rss").await?;
    let entries = parse_feed_entries(&xml, "youtube_rss");
    Ok(entries
        .into_iter()
        .take(limit)
        .map(|e| {
            let video_id = extract_video_id(&e.url).unwrap_or_default();
            YouTubeVideo {
                video_id,
                title: e.title,
                channel: e.author.unwrap_or_default(),
                channel_id: Some(clean_id.to_string()),
                url: e.url,
                views_text: None,
                view_count: None,
                published_text: e.published,
                duration_text: None,
                trend_velocity: None,
            }
        })
        .collect())
}

/// Supported European language codes for the optional `compact_stt` sidecar hook.
///
/// Public YouTube timedtext/subtitle tracks cover all available languages at 0 MB cost
/// and are always fetched first. The optional local `compact_stt` hook is OFF by default,
/// bundles zero model weights, and is limited to these 7 European languages.
pub const COMPACT_STT_SUPPORTED_LANGUAGES: &[&str] = &["en", "es", "fr", "de", "it", "pt", "nl"];

/// Metadata describing an available YouTube timedtext/subtitle track.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptionTrack {
    /// BCP-47 language code (e.g. `"en"`, `"en-US"`, `"es"`, `"ja"`).
    pub language_code: String,
    /// Human-readable track name if present.
    pub name: Option<String>,
    /// `true` when the track is auto-generated speech recognition (`kind == "asr"`).
    pub is_asr: bool,
    /// Direct timedtext XML endpoint URL (kept raw for internal transcript fetch).
    pub base_url: String,
}

impl std::fmt::Debug for CaptionTrack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CaptionTrack")
            .field("language_code", &self.language_code)
            .field("name", &self.name)
            .field("is_asr", &self.is_asr)
            .field_with("base_url", |fmt| {
                write!(fmt, "{:?}", self.redacted_base_url())
            })
            .finish()
    }
}

impl CaptionTrack {
    /// Returns [`Self::base_url`] with ephemeral signature/tracking parameters redacted.
    #[must_use]
    pub fn redacted_base_url(&self) -> String {
        redact_caption_url(&self.base_url)
    }
}

/// Strips sensitive/ephemeral query parameters (`signature`, `sig`, `lsig`, `pot`, `token`,
/// `auth`, `ei`, `expire`, `sparams`, `ip`, `ipbits`, `key`), userinfo, and `#fragment`
/// from a YouTube timedtext caption URL for safe public display.
#[must_use]
pub fn redact_caption_url(url: &str) -> String {
    let no_frag = url.split_once('#').map_or(url, |(before, _)| before);
    let cleaned = if let Some((scheme, rest)) = no_frag.split_once("://") {
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(authority_end);
        if let Some((_, host)) = authority.rsplit_once('@') {
            format!("{scheme}://{host}{tail}")
        } else {
            no_frag.to_string()
        }
    } else {
        no_frag.to_string()
    };
    let Some((base, query)) = cleaned.split_once('?') else {
        return cleaned;
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            let key = pair.split_once('=').map_or(*pair, |(k, _)| k);
            !matches!(
                key.to_ascii_lowercase().as_str(),
                "signature"
                    | "sig"
                    | "lsig"
                    | "pot"
                    | "token"
                    | "auth"
                    | "ei"
                    | "expire"
                    | "sparams"
                    | "ip"
                    | "ipbits"
                    | "key"
            )
        })
        .collect();
    if kept.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", kept.join("&"))
    }
}

/// Configuration for the optional `compact_stt` local audio sidecar hook.
///
/// Disabled by default (`enabled = false`). Zero model weights or C FFI libraries are
/// bundled in `bs-social`. Only the 7 European languages in
/// [`COMPACT_STT_SUPPORTED_LANGUAGES`] are supported when a caller enables an external
/// sidecar binary on a user-provided local audio file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompactSttConfig {
    /// Opt-in flag (defaults to `false`).
    pub enabled: bool,
    /// Path to a user-provided local audio file.
    pub audio_path: Option<String>,
    /// Optional language code (must be one of [`COMPACT_STT_SUPPORTED_LANGUAGES`]).
    pub language: Option<String>,
}

/// Returns `true` if `lang` (or its base subtag, e.g. `"en-US"`) is supported by
/// the optional `compact_stt` sidecar hook.
#[must_use]
pub fn is_compact_stt_language_supported(lang: &str) -> bool {
    let base = lang.trim().to_ascii_lowercase();
    let primary = base.split(['-', '_']).next().unwrap_or("");
    COMPACT_STT_SUPPORTED_LANGUAGES.contains(&primary)
}

/// Optional `compact_stt` sidecar hook stub for user-provided local audio files.
///
/// Always prefers public YouTube timedtext captions first (0 MB, instant, all languages).
/// When invoked explicitly, this function validates configuration and returns a clear
/// diagnostic because no STT weights are bundled in Beast Search.
pub fn compact_stt_hook(config: &CompactSttConfig) -> SocialResult<YouTubeTranscript> {
    if !config.enabled {
        return Err(SocialError::InvalidInput(
            "compact_stt hook is disabled by default; public timedtext captions are fetched first"
                .to_string(),
        ));
    }
    let audio_path = config
        .audio_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            SocialError::InvalidInput(
                "compact_stt requires a user-provided local audio_path".to_string(),
            )
        })?;
    if let Some(lang) = config
        .language
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        && !is_compact_stt_language_supported(lang)
    {
        return Err(SocialError::InvalidInput(format!(
            "compact_stt only supports 7 European languages ({}); got '{lang}'",
            COMPACT_STT_SUPPORTED_LANGUAGES.join(", ")
        )));
    }
    Err(SocialError::SchemaChanged {
        platform: "youtube_compact_stt".to_string(),
        detail: format!(
            "no STT weights bundled for sidecar hook on '{audio_path}'; provide an external compact_stt binary or use public timedtext captions"
        ),
    })
}

/// Configuration for the optional external media sidecar sidecar hook.
///
/// Disabled by default (`enabled = false`). Beast Search NEVER bundles a media sidecar
/// binary, downloads media, solves PO-tokens, or scrapes browser cookies.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaSidecarConfig {
    /// Opt-in flag (defaults to `false`).
    pub enabled: bool,
    /// YouTube video ID or URL to pass to the user-installed media sidecar binary.
    pub url_or_id: Option<String>,
    /// Optional preferred subtitle language code (defaults to `"en"`).
    pub language: Option<String>,
    /// Optional subtitle format (`"vtt"` or `"json3"`, defaults to `"json3"`).
    pub sub_format: Option<String>,
    /// Optional path to a user-installed media sidecar binary.
    pub binary_path: Option<String>,
}

/// Optional media sidecar sidecar hook stub mirroring [`compact_stt_hook`].
///
/// Disabled by default. Validates configuration and returns a structured diagnostic
/// instructing callers how to invoke their own user-installed media sidecar binary in
/// read-only metadata/subtitle mode (`--skip-download`).
pub fn media_sidecar_hook(config: &MediaSidecarConfig) -> SocialResult<YouTubeTranscript> {
    if !config.enabled {
        return Err(SocialError::InvalidInput(
            "media sidecar hook is disabled by default; public timedtext captions are fetched first"
                .to_string(),
        ));
    }
    let target = config
        .url_or_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            SocialError::InvalidInput("media sidecar requires a url_or_id".to_string())
        })?;
    let lang = config
        .language
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("en");
    let sub_format = config
        .sub_format
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("json3");
    let bin = config
        .binary_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("media-sidecar");

    Err(SocialError::SchemaChanged {
        platform: "youtube_media_sidecar".to_string(),
        detail: format!(
            "no media sidecar binary bundled; run user-installed sidecar manually: {bin} --skip-download --write-auto-sub --write-sub --sub-lang {lang} --sub-format {sub_format} --dump-json {target}"
        ),
    })
}

/// Fetches zero-key `oEmbed` metadata for a YouTube video ID or URL.
pub async fn fetch_oembed(
    fetcher: Arc<dyn Fetcher>,
    video_id_or_url: &str,
) -> SocialResult<YouTubeOEmbed> {
    let video_id = extract_video_id(video_id_or_url)
        .ok_or_else(|| SocialError::InvalidInput("invalid YouTube video ID or URL".to_string()))?;
    let watch_url = format!("https://www.youtube.com/watch?v={video_id}");
    let oembed_url = format!(
        "https://www.youtube.com/oembed?url={}&format=json",
        encode_param(&watch_url)
    );
    let body = fetch_text(&*fetcher, api_get(oembed_url), "youtube_oembed").await?;
    let json: Value = serde_json::from_str(&body).map_err(|e| SocialError::SchemaChanged {
        platform: "youtube_oembed".to_string(),
        detail: format!("invalid oEmbed JSON: {e}"),
    })?;
    Ok(YouTubeOEmbed {
        title: json
            .get("title")
            .and_then(Value::as_str)
            .map(str::to_string),
        author_name: json
            .get("author_name")
            .and_then(Value::as_str)
            .map(str::to_string),
        author_url: json
            .get("author_url")
            .and_then(Value::as_str)
            .map(str::to_string),
        thumbnail_url: json
            .get("thumbnail_url")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

/// Extracts `videoDetails` (`shortDescription`, `lengthSeconds`, `keywords`, chapters)
/// from a parsed `ytInitialPlayerResponse` payload.
#[must_use]
pub fn parse_video_details(player: &Value, video_id: &str) -> Option<YouTubeVideoDetails> {
    let details = player.get("videoDetails")?;
    let resolved_id = details
        .get("videoId")
        .and_then(Value::as_str)
        .unwrap_or(video_id)
        .to_string();
    let short_description = details
        .get("shortDescription")
        .and_then(Value::as_str)
        .map(str::to_string);
    let chapters = short_description
        .as_deref()
        .map(parse_description_chapters)
        .unwrap_or_default();
    let length_seconds = details
        .get("lengthSeconds")
        .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse::<u64>().ok()));
    let keywords = details
        .get("keywords")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    Some(YouTubeVideoDetails {
        video_id: resolved_id,
        title: details
            .get("title")
            .and_then(Value::as_str)
            .map(str::to_string),
        author: details
            .get("author")
            .and_then(Value::as_str)
            .map(str::to_string),
        short_description,
        length_seconds,
        keywords,
        chapters,
    })
}

/// Parses timestamp chapter lines (e.g. `0:00 Intro`, `01:23 - Setup`, `1:02:03 Wrap`)
/// from a video description.
#[must_use]
pub fn parse_description_chapters(description: &str) -> Vec<VideoChapter> {
    let mut chapters = Vec::new();
    for line in description.lines() {
        let trimmed = line.trim();
        let Some((ts_token, rest)) = trimmed.split_once(char::is_whitespace) else {
            continue;
        };
        let Some(start_secs) = parse_timestamp_token(ts_token) else {
            continue;
        };
        let title = rest
            .trim()
            .trim_start_matches(['-', '–', '—', ':'])
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        chapters.push(VideoChapter {
            start_secs,
            timestamp: format_timestamp(start_secs),
            title,
        });
    }
    chapters
}

fn parse_timestamp_token(token: &str) -> Option<u64> {
    let clean = token.trim_matches(['(', ')', '[', ']']);
    let parts: Vec<&str> = clean.split(':').collect();
    match parts.as_slice() {
        [m, s] => {
            let mins = m.parse::<u64>().ok()?;
            let secs = s.parse::<u64>().ok()?;
            if secs >= 60 {
                return None;
            }
            Some(mins * 60 + secs)
        }
        [h, m, s] => {
            let hrs = h.parse::<u64>().ok()?;
            let mins = m.parse::<u64>().ok()?;
            let secs = s.parse::<u64>().ok()?;
            if mins >= 60 || secs >= 60 {
                return None;
            }
            Some(hrs * 3600 + mins * 60 + secs)
        }
        _ => None,
    }
}

/// Lists all public timedtext/subtitle tracks exposed by a YouTube watch page (0 MB, instant).
pub async fn list_caption_tracks(
    fetcher: Arc<dyn Fetcher>,
    video_id_or_url: &str,
) -> SocialResult<Vec<CaptionTrack>> {
    let video_id = extract_video_id(video_id_or_url)
        .ok_or_else(|| SocialError::InvalidInput("invalid YouTube video ID or URL".to_string()))?;
    let watch_url = format!("https://www.youtube.com/watch?v={video_id}");
    let html = fetch_text(&*fetcher, public_html_get(watch_url), "youtube").await?;
    let player = extract_embedded_json(&html, "ytInitialPlayerResponse").ok_or_else(|| {
        SocialError::SchemaChanged {
            platform: "youtube".to_string(),
            detail: "ytInitialPlayerResponse not found on watch page".to_string(),
        }
    })?;
    Ok(parse_caption_tracks(&player))
}

fn parse_caption_tracks(player: &Value) -> Vec<CaptionTrack> {
    let Some(tracks) = player
        .pointer("/captions/playerCaptionsTracklistRenderer/captionTracks")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    tracks
        .iter()
        .filter_map(|t| {
            let base_url = t.get("baseUrl").and_then(Value::as_str)?.to_string();
            let language_code = t
                .get("languageCode")
                .and_then(Value::as_str)
                .unwrap_or("und")
                .to_string();
            let is_asr = t.get("kind").and_then(Value::as_str) == Some("asr");
            let name = t.get("name").and_then(extract_runs_text);
            Some(CaptionTrack {
                language_code,
                name,
                is_asr,
                base_url,
            })
        })
        .collect()
}

fn select_best_caption_track<'a>(
    tracks: &'a [CaptionTrack],
    preferred_lang: &str,
) -> Option<&'a CaptionTrack> {
    let pref = preferred_lang.trim().to_ascii_lowercase();
    let pref_primary = pref.split(['-', '_']).next().unwrap_or(pref.as_str());
    tracks
        .iter()
        .find(|t| t.language_code.eq_ignore_ascii_case(&pref) && !t.is_asr)
        .or_else(|| {
            tracks
                .iter()
                .find(|t| t.language_code.eq_ignore_ascii_case(&pref))
        })
        .or_else(|| {
            tracks.iter().find(|t| {
                let lc = t.language_code.to_ascii_lowercase();
                (lc == pref_primary || lc.starts_with(&format!("{pref_primary}-"))) && !t.is_asr
            })
        })
        .or_else(|| {
            tracks.iter().find(|t| {
                let lc = t.language_code.to_ascii_lowercase();
                lc == pref_primary || lc.starts_with(&format!("{pref_primary}-"))
            })
        })
        .or_else(|| tracks.iter().find(|t| !t.is_asr))
        .or_else(|| tracks.first())
}

/// Extracts `--transcript` captions for a video and optionally searches for timestamped quotes.
pub async fn fetch_transcript(
    fetcher: Arc<dyn Fetcher>,
    video_id_or_url: &str,
    preferred_lang: Option<&str>,
    quote_query: Option<&str>,
) -> SocialResult<YouTubeTranscript> {
    let video_id = extract_video_id(video_id_or_url)
        .ok_or_else(|| SocialError::InvalidInput("invalid YouTube video ID or URL".to_string()))?;
    let watch_url = format!("https://www.youtube.com/watch?v={video_id}");
    let html = fetch_text(&*fetcher, public_html_get(watch_url), "youtube").await?;
    let player = extract_embedded_json(&html, "ytInitialPlayerResponse").ok_or_else(|| {
        SocialError::SchemaChanged {
            platform: "youtube".to_string(),
            detail: "ytInitialPlayerResponse not found on watch page".to_string(),
        }
    })?;

    let tracks = parse_caption_tracks(&player);
    if tracks.is_empty() {
        return Err(SocialError::SchemaChanged {
            platform: "youtube".to_string(),
            detail: "captionTracks missing (video may have no captions)".to_string(),
        });
    }

    let lang = preferred_lang.unwrap_or("en");
    let chosen =
        select_best_caption_track(&tracks, lang).ok_or_else(|| SocialError::SchemaChanged {
            platform: "youtube".to_string(),
            detail: "no caption track available".to_string(),
        })?;

    let actual_lang = chosen.language_code.clone();
    let mut body = fetch_text(&*fetcher, api_get(&chosen.base_url), "youtube_captions").await?;
    let mut warnings = Vec::new();
    if body.trim().is_empty() {
        let json3_url = if chosen.base_url.contains("fmt=") {
            chosen.base_url.clone()
        } else if chosen.base_url.contains('?') {
            format!("{}&fmt=json3", chosen.base_url)
        } else {
            format!("{}?fmt=json3", chosen.base_url)
        };
        let mut fallback_req = api_get(json3_url);
        fallback_req.impersonate = bs_core::traits::ImpersonateProfile::Chrome;
        fallback_req.stealthy_headers = true;
        if let Ok(fb_body) = fetch_text(&*fetcher, fallback_req, "youtube_captions").await
            && !fb_body.trim().is_empty()
        {
            body = fb_body;
        }
    }
    let segments = if body.trim().is_empty() {
        warnings.push(
            "YouTube timedtext returned an empty 200 OK response (track may be PO-token-gated or unavailable); retry with optional --stt-sidecar or --media-sidecar"
                .to_string(),
        );
        Vec::new()
    } else {
        parse_timedtext_body(&body)
    };
    let quotes = quote_query
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .map(|q| search_transcript_quotes(&video_id, &segments, q))
        .unwrap_or_default();

    Ok(YouTubeTranscript {
        video_id,
        language: actual_lang,
        segments,
        quotes,
        warnings,
    })
}

/// Searches parsed transcript segments for `query` and formats `&t=...s` deep links.
#[must_use]
pub fn search_transcript_quotes(
    video_id: &str,
    segments: &[TranscriptSegment],
    query: &str,
) -> Vec<TimestampQuote> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    segments
        .iter()
        .filter(|s| s.text.to_lowercase().contains(&needle))
        .map(|s| {
            let secs = s.start_secs.max(0.0).floor() as u64;
            TimestampQuote {
                start_secs: s.start_secs,
                timestamp: format_timestamp(secs),
                text: s.text.clone(),
                url: format!("https://www.youtube.com/watch?v={video_id}&t={secs}s"),
            }
        })
        .collect()
}

fn format_timestamp(total_secs: u64) -> String {
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn parse_timedtext_body(body: &str) -> Vec<TranscriptSegment> {
    let trimmed = body.trim();
    if trimmed.starts_with('{') {
        return parse_timedtext_json3(trimmed);
    }
    if trimmed.contains("<p ") || trimmed.contains("<p>") {
        let srv3 = parse_timedtext_srv3(trimmed);
        if !srv3.is_empty() {
            return srv3;
        }
    }
    parse_timedtext_xml(trimmed)
}

fn parse_timedtext_json3(json: &str) -> Vec<TranscriptSegment> {
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(events) = val.get("events").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for event in events {
        let Some(segs) = event.get("segs").and_then(Value::as_array) else {
            continue;
        };
        let text: String = segs
            .iter()
            .filter_map(|s| s.get("utf8").and_then(Value::as_str))
            .collect();
        let clean = text.replace('\n', " ").trim().to_string();
        if clean.is_empty() {
            continue;
        }
        let start_secs = event.get("tStartMs").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
        let duration_secs = event
            .get("dDurationMs")
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
            / 1000.0;
        out.push(TranscriptSegment {
            start_secs,
            duration_secs,
            text: clean,
        });
    }
    out
}

fn parse_timedtext_srv3(xml: &str) -> Vec<TranscriptSegment> {
    let mut out = Vec::new();
    for block in extract_blocks(xml, "p") {
        let Some(gt) = block.find('>') else { continue };
        let open_tag = &block[..gt];
        let inner = block[gt + 1..]
            .strip_suffix("</p>")
            .unwrap_or(&block[gt + 1..]);
        let start_secs = extract_attr(open_tag, "t")
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0)
            / 1000.0;
        let duration_secs = extract_attr(open_tag, "d")
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0)
            / 1000.0;
        let stripped = strip_inline_tags(inner);
        let text = decode_xml_entities(&stripped)
            .replace('\n', " ")
            .trim()
            .to_string();
        if !text.is_empty() {
            out.push(TranscriptSegment {
                start_secs,
                duration_secs,
                text,
            });
        }
    }
    out
}

fn strip_inline_tags(input: &str) -> String {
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

fn parse_timedtext_xml(xml: &str) -> Vec<TranscriptSegment> {
    let mut out = Vec::new();
    for block in extract_blocks(xml, "text") {
        let Some(gt) = block.find('>') else { continue };
        let open_tag = &block[..gt];
        let inner = block[gt + 1..]
            .strip_suffix("</text>")
            .unwrap_or(&block[gt + 1..]);
        let start_secs = extract_attr(open_tag, "start")
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0);
        let duration_secs = extract_attr(open_tag, "dur")
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0);
        let text = decode_xml_entities(inner)
            .replace('\n', " ")
            .trim()
            .to_string();
        if !text.is_empty() {
            out.push(TranscriptSegment {
                start_secs,
                duration_secs,
                text,
            });
        }
    }
    if out.is_empty() && (xml.contains("<p ") || xml.contains("<p>")) {
        return parse_timedtext_srv3(xml);
    }
    out
}

fn extract_embedded_json(html: &str, marker: &str) -> Option<Value> {
    let patterns = [
        format!("var {marker} = "),
        format!("window[\"{marker}\"] = "),
        format!("{marker} = "),
    ];
    for pat in patterns {
        if let Some(idx) = html.find(&pat) {
            let after = &html[idx + pat.len()..];
            if let Some(json_slice) = slice_balanced_json(after)
                && let Ok(val) = serde_json::from_str::<Value>(json_slice)
            {
                return Some(val);
            }
        }
    }
    None
}

fn slice_balanced_json(input: &str) -> Option<&str> {
    let start = input.find('{')?;
    let bytes = input.as_bytes();
    let mut depth = 0usize;
    let mut in_str = false;
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate().skip(start) {
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&input[start..=i]);
                }
            }
            _ => {}
        }
    }
    None
}

fn collect_video_renderers(val: &Value, out: &mut Vec<YouTubeVideo>, limit: usize) {
    if out.len() >= limit {
        return;
    }
    match val {
        Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer")
                && let Some(video) = parse_video_renderer(vr)
            {
                out.push(video);
                if out.len() >= limit {
                    return;
                }
            }
            for v in map.values() {
                collect_video_renderers(v, out, limit);
                if out.len() >= limit {
                    return;
                }
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_video_renderers(v, out, limit);
                if out.len() >= limit {
                    return;
                }
            }
        }
        _ => {}
    }
}

fn parse_video_renderer(vr: &Value) -> Option<YouTubeVideo> {
    let video_id = vr.get("videoId")?.as_str()?.to_string();
    let title = extract_runs_text(vr.get("title")?)?;
    let channel = vr
        .get("ownerText")
        .and_then(extract_runs_text)
        .unwrap_or_default();
    let channel_id = vr
        .pointer("/ownerText/runs/0/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .map(str::to_string);
    let views_text = vr
        .get("viewCountText")
        .and_then(extract_runs_text)
        .or_else(|| {
            vr.pointer("/viewCountText/simpleText")
                .and_then(Value::as_str)
                .map(str::to_string)
        });
    let published_text = vr
        .pointer("/publishedTimeText/simpleText")
        .and_then(Value::as_str)
        .map(str::to_string);
    let duration_text = vr
        .pointer("/lengthText/simpleText")
        .and_then(Value::as_str)
        .map(str::to_string);
    let view_count = views_text.as_deref().and_then(parse_view_count);
    let trend_velocity = match (
        view_count,
        published_text.as_deref().and_then(parse_age_hours),
    ) {
        (Some(views), Some(hours)) if hours > 0.0 => Some(views as f64 / hours),
        _ => None,
    };

    Some(YouTubeVideo {
        url: format!("https://www.youtube.com/watch?v={video_id}"),
        video_id,
        title,
        channel,
        channel_id,
        views_text,
        view_count,
        published_text,
        duration_text,
        trend_velocity,
    })
}

fn extract_runs_text(v: &Value) -> Option<String> {
    if let Some(simple) = v.get("simpleText").and_then(Value::as_str) {
        return Some(simple.to_string());
    }
    let runs = v.get("runs")?.as_array()?;
    let joined: String = runs
        .iter()
        .filter_map(|r| r.get("text").and_then(Value::as_str))
        .collect();
    if joined.is_empty() {
        None
    } else {
        Some(joined)
    }
}

fn collect_post_renderers(val: &Value, default_post_id: &str, out: &mut Vec<YouTubePost>) {
    match val {
        Value::Object(map) => {
            if let Some(thread) = map.get("backstagePostThreadRenderer")
                && let Some(pr) = thread.pointer("/post/backstagePostRenderer")
                && let Some(post) = parse_backstage_post_renderer(pr, default_post_id)
                && !out.iter().any(|p| p.post_id == post.post_id)
            {
                out.push(post);
                return;
            }
            if let Some(pr) = map.get("backstagePostRenderer")
                && let Some(post) = parse_backstage_post_renderer(pr, default_post_id)
                && !out.iter().any(|p| p.post_id == post.post_id)
            {
                out.push(post);
                return;
            }
            for v in map.values() {
                collect_post_renderers(v, default_post_id, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_post_renderers(v, default_post_id, out);
            }
        }
        _ => {}
    }
}

fn parse_backstage_post_renderer(pr: &Value, default_post_id: &str) -> Option<YouTubePost> {
    let post_id = pr
        .get("postId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_post_id)
        .to_string();
    let author = pr
        .get("authorText")
        .and_then(extract_runs_text)
        .unwrap_or_default();
    let author_channel_id = pr
        .pointer("/authorEndpoint/browseEndpoint/browseId")
        .or_else(|| pr.pointer("/authorText/runs/0/navigationEndpoint/browseEndpoint/browseId"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let text = pr
        .get("contentText")
        .and_then(extract_runs_text)
        .unwrap_or_default();
    let published_text = pr.get("publishedTimeText").and_then(extract_runs_text);
    let vote_count_text = pr
        .get("voteCount")
        .and_then(extract_runs_text)
        .or_else(|| {
            pr.pointer("/actionButtons/commentActionButtonsRenderer/likeButton/toggleButtonRenderer/accessibilityData/accessibilityData/label")
                .and_then(Value::as_str)
                .map(str::to_string)
        });
    let attachment_summary = pr
        .get("backstageAttachment")
        .and_then(summarize_backstage_attachment);

    Some(YouTubePost {
        url: format!("https://www.youtube.com/post/{post_id}"),
        post_id,
        author,
        author_channel_id,
        text,
        published_text,
        vote_count_text,
        attachment_summary,
    })
}

fn summarize_backstage_attachment(att: &Value) -> Option<String> {
    if let Some(poll) = att.get("pollRenderer") {
        let choices: Vec<String> = poll
            .get("choices")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|c| c.get("text").and_then(extract_runs_text))
                    .collect()
            })
            .unwrap_or_default();
        let total_votes = poll.get("totalVotes").and_then(extract_runs_text);
        if !choices.is_empty() {
            return Some(match total_votes {
                Some(votes) => format!("poll ({votes}): {}", choices.join(" | ")),
                None => format!("poll: {}", choices.join(" | ")),
            });
        }
        return total_votes.map(|v| format!("poll ({v})"));
    }
    if let Some(video) = att.get("videoRenderer") {
        return video
            .get("title")
            .and_then(extract_runs_text)
            .map(|t| format!("video: {t}"));
    }
    if let Some(multi) = att.get("postMultiImageRenderer") {
        let count = multi
            .get("images")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        return Some(format!("{count} images"));
    }
    if att.get("backstageImageRenderer").is_some() {
        return Some("image".to_string());
    }
    None
}

/// Extracts a YouTube community post ID from a `/post/<id>` URL.
#[must_use]
pub fn extract_post_id(input: &str) -> Option<String> {
    let s = input.trim();
    let idx = s.find("/post/")?;
    let rest = &s[idx + "/post/".len()..];
    let id: String = rest
        .chars()
        .take_while(|&c| c != '?' && c != '#' && c != '&' && c != '/')
        .collect();
    if id.len() < 6
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        None
    } else {
        Some(id)
    }
}

/// Extracts an 11-character YouTube video ID from a URL or bare ID.
#[must_use]
pub fn extract_video_id(input: &str) -> Option<String> {
    let s = input.trim();
    if s.len() == 11
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Some(s.to_string());
    }
    if let Some(idx) = s.find("v=") {
        let rest = &s[idx + 2..];
        let id: String = rest.chars().take_while(|&c| c != '&' && c != '#').collect();
        if !id.is_empty() {
            return Some(id);
        }
    }
    for prefix in ["youtu.be/", "/shorts/", "/embed/", "/live/", "/v/"] {
        if let Some(idx) = s.find(prefix) {
            let rest = &s[idx + prefix.len()..];
            let id: String = rest
                .chars()
                .take_while(|&c| c != '?' && c != '#' && c != '&' && c != '/')
                .collect();
            if !id.is_empty() {
                return Some(id);
            }
        }
    }
    None
}

fn parse_view_count(s: &str) -> Option<u64> {
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.parse::<u64>().ok()
}

fn parse_age_hours(s: &str) -> Option<f64> {
    let lower = s.to_ascii_lowercase();
    let num = lower
        .split_whitespace()
        .find_map(|w| w.parse::<f64>().ok())
        .unwrap_or(1.0);
    if lower.contains("minute") {
        Some((num / 60.0).max(0.25))
    } else if lower.contains("hour") {
        Some(num.max(1.0))
    } else if lower.contains("day") {
        Some(num * 24.0)
    } else if lower.contains("week") {
        Some(num * 24.0 * 7.0)
    } else if lower.contains("month") {
        Some(num * 24.0 * 30.0)
    } else if lower.contains("year") {
        Some(num * 24.0 * 365.0)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn youtube_search_parses_yt_initial_data_and_velocity() {
        let html = r#"<html><script>var ytInitialData = {"contents":{"twoColumnSearchResultsRenderer":{"primaryContents":{"sectionListRenderer":{"contents":[{"itemSectionRenderer":{"contents":[{"videoRenderer":{"videoId":"dQw4w9WgXcQ","title":{"runs":[{"text":"Rust Async Deep Dive"}]},"ownerText":{"runs":[{"text":"Rustacean","navigationEndpoint":{"browseEndpoint":{"browseId":"UC123"}}}]},"viewCountText":{"simpleText":"12,000 views"},"publishedTimeText":{"simpleText":"2 days ago"},"lengthText":{"simpleText":"15:00"}}}]}}]}}}}};</script></html>"#;
        let mock = Arc::new(MockFetcher::new().with_html("youtube.com/results", html));
        let res = search_youtube(mock.clone(), "rust async", 5)
            .await
            .expect("yt");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].video_id, "dQw4w9WgXcQ");
        assert_eq!(res.items[0].view_count, Some(12_000));
        assert_eq!(res.items[0].trend_velocity, Some(250.0));
    }

    #[tokio::test]
    async fn youtube_rss_and_transcript_quotes_work() {
        let rss = r#"<feed><entry><title>Release Video</title><link href="https://www.youtube.com/watch?v=abc12345678"/><author><name>Chan</name></author><published>2026-01-01T00:00:00Z</published></entry></feed>"#;
        let watch_html = r#"<html><script>var ytInitialPlayerResponse = {"captions":{"playerCaptionsTracklistRenderer":{"captionTracks":[{"baseUrl":"https://www.youtube.com/api/timedtext?v=abc12345678","languageCode":"en"}]}}};</script></html>"#;
        let timedtext = r#"<transcript><text start="12.5" dur="3.0">Welcome to Rust</text><text start="75.2" dur="4.0">Zero cost abstractions rule</text></transcript>"#;
        let mock = Arc::new(
            MockFetcher::new()
                .with_xml("feeds/videos.xml", rss)
                .with_html("youtube.com/watch", watch_html)
                .with_xml("api/timedtext", timedtext),
        );

        let vids = watch_channel_rss(mock.clone(), "UC123", 5)
            .await
            .expect("rss");
        assert_eq!(vids.len(), 1);
        assert_eq!(vids[0].video_id, "abc12345678");

        let tr = fetch_transcript(
            mock.clone(),
            "abc12345678",
            Some("en"),
            Some("abstractions"),
        )
        .await
        .expect("transcript");
        mock.assert_no_fallbacks();
        assert_eq!(tr.segments.len(), 2);
        assert_eq!(tr.quotes.len(), 1);
        assert_eq!(tr.quotes[0].timestamp, "01:15");
        assert!(tr.quotes[0].url.ends_with("&t=75s"));
    }

    #[test]
    fn extract_post_id_detects_community_post_urls() {
        assert_eq!(
            extract_post_id("https://www.youtube.com/post/UgkxAbCd123456"),
            Some("UgkxAbCd123456".to_string())
        );
        assert_eq!(
            extract_post_id("https://youtube.com/post/UgkxXyZ?lc=abc#top"),
            Some("UgkxXyZ".to_string())
        );
        assert_eq!(
            extract_post_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            None
        );
        assert_eq!(extract_post_id("https://www.youtube.com/post/Ugkx"), None);
        assert_eq!(
            extract_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            Some("dQw4w9WgXcQ".to_string())
        );
        assert_eq!(
            extract_video_id("https://youtu.be/dQw4w9WgXcQ"),
            Some("dQw4w9WgXcQ".to_string())
        );
        assert_eq!(
            extract_video_id("https://www.youtube.com/shorts/dQw4w9WgXcQ"),
            Some("dQw4w9WgXcQ".to_string())
        );
    }

    #[tokio::test]
    async fn fetch_community_post_parses_backstage_post_and_poll() {
        let html = r#"<html><script>var ytInitialData = {"contents":{"twoColumnBrowseResultsRenderer":{"tabs":[{"tabRenderer":{"content":{"sectionListRenderer":{"contents":[{"itemSectionRenderer":{"contents":[{"backstagePostThreadRenderer":{"post":{"backstagePostRenderer":{"postId":"UgkxTestPost1","authorText":{"runs":[{"text":"RustChannel","navigationEndpoint":{"browseEndpoint":{"browseId":"UC999"}}}]},"authorEndpoint":{"browseEndpoint":{"browseId":"UC999"}},"contentText":{"runs":[{"text":"Next video topic? "},{"text":"Vote below!"}]},"publishedTimeText":{"runs":[{"text":"3 days ago"}]},"voteCount":{"simpleText":"1.2K"},"backstageAttachment":{"pollRenderer":{"totalVotes":{"simpleText":"420 votes"},"choices":[{"text":{"runs":[{"text":"Async"}]}},{"text":{"runs":[{"text":"Macros"}]}}]}}}}}}]}}]}}}}]}}};</script></html>"#;
        let mock = Arc::new(MockFetcher::new().with_html("youtube.com/post/UgkxTestPost1", html));
        let res = fetch_community_post(mock.clone(), "https://www.youtube.com/post/UgkxTestPost1")
            .await
            .expect("post");
        mock.assert_no_fallbacks();
        assert!(res.warnings.is_empty());
        assert_eq!(res.items.len(), 1);
        let post = &res.items[0];
        assert_eq!(post.post_id, "UgkxTestPost1");
        assert_eq!(post.author, "RustChannel");
        assert_eq!(post.author_channel_id.as_deref(), Some("UC999"));
        assert_eq!(post.text, "Next video topic? Vote below!");
        assert_eq!(post.published_text.as_deref(), Some("3 days ago"));
        assert_eq!(post.vote_count_text.as_deref(), Some("1.2K"));
        assert_eq!(
            post.attachment_summary.as_deref(),
            Some("poll (420 votes): Async | Macros")
        );
    }

    #[tokio::test]
    async fn fetch_community_post_warns_when_no_post_renderer_found() {
        let html = r#"<html><script>var ytInitialData = {"contents":{}};</script></html>"#;
        let mock = Arc::new(MockFetcher::new().with_html("youtube.com/post/UgkxMissing", html));
        let res = fetch_community_post(mock.clone(), "https://www.youtube.com/post/UgkxMissing")
            .await
            .expect("post");
        mock.assert_no_fallbacks();
        assert!(res.items.is_empty());
        assert_eq!(res.warnings.len(), 1);
        match &res.warnings[0] {
            PlatformDiagnostic::SourceError { platform, detail } => {
                assert_eq!(platform, "youtube_post");
                assert!(detail.contains("backstagePostRenderer"));
            }
            other => panic!("expected SourceError diagnostic, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn lists_tracks_and_prefers_manual_region_match() {
        let watch_html = r#"<html><script>var ytInitialPlayerResponse = {"captions":{"playerCaptionsTracklistRenderer":{"captionTracks":[{"baseUrl":"https://www.youtube.com/api/timedtext?lang=en-asr","languageCode":"en","kind":"asr","name":{"simpleText":"English (auto)"}},{"baseUrl":"https://www.youtube.com/api/timedtext?lang=en-GB","languageCode":"en-GB","name":{"simpleText":"English (UK)"}},{"baseUrl":"https://www.youtube.com/api/timedtext?lang=ja","languageCode":"ja","name":{"simpleText":"Japanese"}}]}}};</script></html>"#;
        let mock = Arc::new(MockFetcher::new().with_html("youtube.com/watch", watch_html));
        let tracks = list_caption_tracks(mock, "abc12345678")
            .await
            .expect("tracks");
        assert_eq!(tracks.len(), 3);
        let picked = select_best_caption_track(&tracks, "en-US").expect("best");
        assert_eq!(picked.language_code, "en-GB");
        assert!(!picked.is_asr);
    }

    #[test]
    fn compact_stt_hook_is_opt_in_and_validates_languages() {
        assert!(!CompactSttConfig::default().enabled);
        assert!(compact_stt_hook(&CompactSttConfig::default()).is_err());

        assert!(is_compact_stt_language_supported("en"));
        assert!(is_compact_stt_language_supported("de-DE"));
        assert!(!is_compact_stt_language_supported("ja"));

        let unsupported = CompactSttConfig {
            enabled: true,
            audio_path: Some("sample.wav".to_string()),
            language: Some("ja".to_string()),
        };
        let err = compact_stt_hook(&unsupported).expect_err("ja unsupported");
        assert!(err.to_string().contains("7 European languages"));

        let enabled = CompactSttConfig {
            enabled: true,
            audio_path: Some("sample.wav".to_string()),
            language: Some("fr".to_string()),
        };
        let err = compact_stt_hook(&enabled).expect_err("no weights bundled");
        assert!(err.to_string().contains("no STT weights bundled"));
    }

    #[test]
    fn extract_video_id_supports_all_url_shapes() {
        assert_eq!(
            extract_video_id("dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=10s").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_video_id("https://youtu.be/dQw4w9WgXcQ?si=abc").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_video_id("https://www.youtube.com/shorts/abc12345678?feature=share").as_deref(),
            Some("abc12345678")
        );
        assert_eq!(
            extract_video_id("https://www.youtube.com/embed/xyz98765432").as_deref(),
            Some("xyz98765432")
        );
        assert_eq!(
            extract_video_id("https://www.youtube.com/live/liv12345678?si=1").as_deref(),
            Some("liv12345678")
        );
        assert_eq!(
            extract_video_id("https://www.youtube.com/v/old12345678").as_deref(),
            Some("old12345678")
        );
        assert_eq!(extract_video_id("https://example.com/not-youtube"), None);
    }

    #[tokio::test]
    async fn empty_200_timedtext_returns_diagnostic_warning() {
        let watch_html = r#"<html><script>var ytInitialPlayerResponse = {"captions":{"playerCaptionsTracklistRenderer":{"captionTracks":[{"baseUrl":"https://www.youtube.com/api/timedtext?v=abc12345678&fmt=json3","languageCode":"en"}]}}};</script></html>"#;
        let mock = Arc::new(
            MockFetcher::new()
                .with_html("youtube.com/watch", watch_html)
                .with_xml("api/timedtext", ""),
        );
        let tr = fetch_transcript(mock.clone(), "abc12345678", Some("en"), None)
            .await
            .expect("empty 200 transcript");
        mock.assert_no_fallbacks();
        assert!(tr.segments.is_empty());
        assert_eq!(tr.warnings.len(), 1);
        assert!(tr.warnings[0].contains("--stt-sidecar"));
        assert!(tr.warnings[0].contains("--media-sidecar"));
    }

    #[test]
    fn parses_json3_and_srv3_captions() {
        let json3 = r#"{"events":[{"tStartMs":1500,"dDurationMs":2500,"segs":[{"utf8":"Hello "},{"utf8":"Rust"}]},{"tStartMs":4000,"dDurationMs":1000,"segs":[{"utf8":"\n"}]}]}"#;
        let segs = parse_timedtext_body(json3);
        assert_eq!(segs.len(), 1);
        assert!((segs[0].start_secs - 1.5).abs() < f64::EPSILON);
        assert!((segs[0].duration_secs - 2.5).abs() < f64::EPSILON);
        assert_eq!(segs[0].text, "Hello Rust");

        let srv3 = r#"<timedtext><body><p t="2000" d="3000"><s>First</s> <s>line</s></p><p t="5500" d="1500">Second &amp; final</p></body></timedtext>"#;
        let srv_segs = parse_timedtext_body(srv3);
        assert_eq!(srv_segs.len(), 2);
        assert!((srv_segs[0].start_secs - 2.0).abs() < f64::EPSILON);
        assert_eq!(srv_segs[0].text, "First line");
        assert_eq!(srv_segs[1].text, "Second & final");
    }

    #[tokio::test]
    async fn oembed_fallback_and_video_details_parse_correctly() {
        let oembed_json = r#"{"title":"Demo Video","author_name":"Demo Channel","author_url":"https://www.youtube.com/@demo","thumbnail_url":"https://i.ytimg.com/vi/abc12345678/hqdefault.jpg"}"#;
        let mock = Arc::new(MockFetcher::new().with_json("youtube.com/oembed", oembed_json));
        let oembed = fetch_oembed(mock.clone(), "https://www.youtube.com/shorts/abc12345678")
            .await
            .expect("oembed");
        mock.assert_no_fallbacks();
        assert_eq!(oembed.title.as_deref(), Some("Demo Video"));
        assert_eq!(oembed.author_name.as_deref(), Some("Demo Channel"));

        let player: Value = serde_json::from_str(
            r#"{"videoDetails":{"videoId":"abc12345678","title":"Deep Dive","author":"Chan","lengthSeconds":"365","keywords":["rust","search"],"shortDescription":"0:00 Intro\n01:30 - Architecture\n1:02:03 Wrap up"}}"#,
        )
        .expect("player json");
        let details = parse_video_details(&player, "abc12345678").expect("details");
        assert_eq!(details.length_seconds, Some(365));
        assert_eq!(details.keywords, vec!["rust", "search"]);
        assert_eq!(details.chapters.len(), 3);
        assert_eq!(details.chapters[0].start_secs, 0);
        assert_eq!(details.chapters[1].title, "Architecture");
        assert_eq!(details.chapters[2].start_secs, 3723);
    }

    #[test]
    fn media_sidecar_hook_is_opt_in_and_never_bundles_binary() {
        assert!(!MediaSidecarConfig::default().enabled);
        assert!(media_sidecar_hook(&MediaSidecarConfig::default()).is_err());

        let enabled = MediaSidecarConfig {
            enabled: true,
            url_or_id: Some("https://www.youtube.com/shorts/abc12345678".to_string()),
            language: Some("en".to_string()),
            sub_format: Some("json3".to_string()),
            binary_path: None,
        };
        let err = media_sidecar_hook(&enabled).expect_err("no binary bundled");
        assert!(err.to_string().contains("--skip-download"));
        assert!(err.to_string().contains("no media sidecar binary bundled"));
    }

    #[test]
    fn redact_caption_url_strips_ephemeral_params() {
        let raw = "https://www.youtube.com/api/timedtext?v=abc12345678&lang=en&ip=203.0.113.1&ipbits=0&key=yt8&signature=SECRET&ei=TRACK&expire=9999&sparams=v,lang&fmt=json3";
        let redacted = redact_caption_url(raw);
        assert!(redacted.contains("v=abc12345678"));
        assert!(redacted.contains("lang=en"));
        assert!(redacted.contains("fmt=json3"));
        assert!(!redacted.contains("ip="));
        assert!(!redacted.contains("ipbits="));
        assert!(!redacted.contains("key="));
        assert!(!redacted.contains("signature="));
        assert!(!redacted.contains("ei="));
        assert!(!redacted.contains("expire="));
        assert!(!redacted.contains("sparams="));
        let track = CaptionTrack {
            language_code: "en".to_string(),
            name: None,
            is_asr: false,
            base_url: raw.to_string(),
        };
        assert_eq!(track.redacted_base_url(), redacted);
        let debug_str = format!("{track:?}");
        assert!(debug_str.contains("v=abc12345678"));
        assert!(!debug_str.contains("SECRET"));
        assert!(!debug_str.contains("TRACK"));
        assert!(!debug_str.contains("203.0.113.1"));
        assert!(!debug_str.contains("yt8"));
        assert!(!debug_str.contains("9999"));

        let with_userinfo =
            "https://user:PASS@www.youtube.com/api/timedtext?v=xyz&pot=POT_SECRET#frag";
        let redacted_ui = redact_caption_url(with_userinfo);
        assert_eq!(redacted_ui, "https://www.youtube.com/api/timedtext?v=xyz");
        assert!(!redacted_ui.contains("PASS"));
        assert!(!redacted_ui.contains("POT_SECRET"));
        assert!(!redacted_ui.contains("#frag"));
    }

    #[test]
    fn parses_youtube_chapters_heat_markers_and_gating_flags() {
        let data: Value = serde_json::from_str(
            r#"{
                "playabilityStatus": {
                    "status": "LOGIN_REQUIRED",
                    "reason": "Sign in to confirm you're not a bot"
                },
                "captions": {
                    "playerCaptionsTracklistRenderer": {
                        "captionTracks": [
                            {"baseUrl": "https://www.youtube.com/api/timedtext?v=abc&pot=123", "languageCode": "en"}
                        ]
                    }
                },
                "chapters": [
                    {"chapterRenderer": {"title": {"simpleText": "Intro"}, "timeRangeStartMillis": 0}},
                    {"macroMarkersListItemRenderer": {"title": {"simpleText": "Demo"}, "timeDescription": {"simpleText": "01:30"}, "onTap": {"watchEndpoint": {"startTimeSeconds": 90}}}}
                ],
                "markers": [
                    {"heatMarkerRenderer": {"timeRangeStartMillis": 10000, "markerDurationMillis": 5000, "heatMarkerIntensityScoreNormalized": 0.92}},
                    {"heatMarkerRenderer": {"timeRangeStartMillis": 0, "markerDurationMillis": 5000, "heatMarkerIntensityScoreNormalized": "0.25"}}
                ]
            }"#,
        )
        .expect("json");

        let chapters = parse_youtube_chapters(&data);
        assert_eq!(chapters.len(), 2);
        assert_eq!(chapters[0].title, "Intro");
        assert_eq!(chapters[1].start_secs, 90);
        assert_eq!(chapters[1].timestamp, "01:30");

        let heat = parse_heat_markers(&data);
        assert_eq!(heat.len(), 2);
        assert_eq!(heat[0].start_millis, 0);
        assert!((heat[0].intensity_score - 0.25).abs() < f64::EPSILON);
        assert!((heat[1].intensity_score - 0.92).abs() < f64::EPSILON);

        let flags = detect_player_gating(&data, true);
        assert!(flags.auth_or_challenge_gated);
        assert!(flags.potoken_required);
        assert!(flags.reason.as_deref().is_some_and(|r| r.contains("bot")));
    }
}
