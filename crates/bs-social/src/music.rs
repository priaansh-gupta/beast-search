#![forbid(unsafe_code)]
//! Zero-key Creative Commons and open music search (`bs music`).
//!
//! Default zero-key CC0 / open-data backbone:
//! - **MusicBrainz** (CC0 metadata, Lucene query escaping, 1 req/s rate-limit governor, contactable `User-Agent`).
//! - **Cover Art Archive** (CC0 release front/back artwork & thumbnails).
//! - **ListenBrainz** (zero-key read API for popular recordings and similar artists).
//! - **LRCLIB** (exact `/api/get` & fuzzy `/api/search` plain and synced `.lrc` lyrics).
//! - **Radio Browser** (Public Domain station index with shuffled mirror pool & live stream URLs).
//! - **Wikidata** (CC0 1.0 entity lookup URL builder & parser).
//! - **Openverse Audio** (`api.openverse.org/v1/audio/` with CC0 / CC-BY license filtering).
//!
//! ## Policy & 2026 Rules
//! - **Excluded**: Deezer (sunsetting Jan 2027) and Free Music Archive / FMA (defunct).
//! - **Opt-in only**: iTunes Search API is disabled by default and runs only when
//!   `source == Some("itunes")`, attaching the required Apple attribution note.
//! - **Optional BYOK**: `JAMENDO_CLIENT_ID` and `AUDIODB_KEY` are never required and are
//!   only consulted when explicitly requested.

use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bs_core::ssrf::validate_public_http_url;
use bs_core::traits::{FetchRequest, Fetcher};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Mutex;
use tokio::task::JoinSet;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult};
use crate::util::{
    api_get, check_status, elapsed_ms, encode_param, error_to_diagnostic, fetch_json,
    truncate_chars,
};

/// Contactable `User-Agent` required by MusicBrainz, Cover Art Archive, LRCLIB, and Radio Browser.
pub const MUSIC_USER_AGENT: &str = concat!(
    "beast-search/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/beast-search/beast-search; music-client)"
);

/// Minimum interval enforced between MusicBrainz API requests (1 req/s policy + safety margin).
pub const MUSICBRAINZ_MIN_INTERVAL: Duration = Duration::from_millis(1100);

/// Required attribution notice when opt-in `source == Some("itunes")` is used.
pub const APPLE_ITUNES_ATTRIBUTION: &str =
    "Music metadata and previews provided courtesy of Apple iTunes Search API (opt-in only).";

/// Excluded source identifiers with 2026 deprecation/shutdown reasons.
pub const EXCLUDED_SOURCES: &[(&str, &str)] = &[
    (
        "deezer",
        "Deezer public API is excluded (sunsetting January 2027)",
    ),
    ("fma", "Free Music Archive (FMA) API is excluded (defunct)"),
    (
        "freemusicarchive",
        "Free Music Archive (FMA) API is excluded (defunct)",
    ),
];

/// Known Radio Browser API mirrors (Public Domain station directory).
pub const RADIO_BROWSER_MIRRORS: &[&str] = &[
    "https://all.api.radio-browser.info",
    "https://de1.api.radio-browser.info",
    "https://de2.api.radio-browser.info",
    "https://nl1.api.radio-browser.info",
    "https://at1.api.radio-browser.info",
];

/// MusicBrainz API base URL.
const MUSICBRAINZ_BASE: &str = "https://musicbrainz.org/ws/2";
/// Cover Art Archive API base URL.
const COVERART_BASE: &str = "https://coverartarchive.org/release";
/// ListenBrainz API base URL.
const LISTENBRAINZ_BASE: &str = "https://api.listenbrainz.org/1";
/// LRCLIB API base URL.
const LRCLIB_BASE: &str = "https://lrclib.net/api";
/// Openverse Audio API base URL.
const OPENVERSE_AUDIO_BASE: &str = "https://api.openverse.org/v1/audio/";
/// Supported Openverse Audio upstream source filters.
pub const OPENVERSE_AUDIO_SOURCES: &[&str] = &["freesound", "jamendo", "wikimedia_audio"];
/// Openverse anonymous rate-limit guidance (requests per minute).
pub const OPENVERSE_AUDIO_ANON_RPM: u32 = 20;
/// Openverse anonymous rate-limit guidance (requests per day).
pub const OPENVERSE_AUDIO_ANON_RPD: u32 = 200;
/// Explicit BBC Sound Effects RemArc license warning (non-commercial only).
pub const BBC_REMARC_LICENSE_WARNING: &str = "BBC Sound Effects are licensed under RemArc for personal, educational, and research use ONLY — NOT cleared for commercial use without a separate license.";
/// BBC Sound Effects discovery search URL.
const BBC_SFX_SEARCH_BASE: &str = "https://sound-effects.bbcrewind.co.uk/search";
/// Mixkit royalty-free SFX discovery URL.
const MIXKIT_SFX_BASE: &str = "https://mixkit.co/free-sound-effects/";
/// Pixabay royalty-free SFX discovery URL.
const PIXABAY_SFX_BASE: &str = "https://pixabay.com/sound-effects/search/";
/// Open Audio Search transcript-indexed podcast/radio discovery URL.
const OPEN_AUDIO_SEARCH_BASE: &str = "https://openaudiosearch.org/";
/// Optional Freesound API v2 text search base URL (`FREESOUND_API_KEY`, `required: false`).
const FREESOUND_API_BASE: &str = "https://freesound.org/apiv2/search/text/";
/// Wikidata Action API base URL.
const WIKIDATA_API_BASE: &str = "https://www.wikidata.org/w/api.php";
/// iTunes Search API base URL (opt-in only).
const ITUNES_SEARCH_BASE: &str = "https://itunes.apple.com/search";
/// Jamendo API base URL (optional `JAMENDO_CLIENT_ID`).
const JAMENDO_API_BASE: &str = "https://api.jamendo.com/v3.0/tracks/";
/// TheAudioDB API base URL (optional `AUDIODB_KEY`).
const AUDIODB_API_BASE: &str = "https://www.theaudiodb.com/api/v1/json";

/// Metadata for an optional environment variable used by opt-in music providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OptionalMusicEnvSpec {
    /// Canonical provider slug (`"jamendo"` or `"audiodb"`).
    pub source: &'static str,
    /// Environment variable name.
    pub env_var: &'static str,
    /// Always `false` — Beast Search never requires music API keys.
    pub required: bool,
    /// Short license/usage note.
    pub note: &'static str,
}

const OPTIONAL_MUSIC_ENV_SPECS: &[OptionalMusicEnvSpec] = &[
    OptionalMusicEnvSpec {
        source: "jamendo",
        env_var: "JAMENDO_CLIENT_ID",
        required: false,
        note: "Optional Creative Commons streaming catalog (only queried when explicitly requested).",
    },
    OptionalMusicEnvSpec {
        source: "audiodb",
        env_var: "AUDIODB_KEY",
        required: false,
        note: "Optional TheAudioDB metadata key (only queried when explicitly requested).",
    },
    OptionalMusicEnvSpec {
        source: "freesound",
        env_var: "FREESOUND_API_KEY",
        required: false,
        note: "Optional Freesound API v2 key for direct SFX search (zero-key Openverse Audio is used by default).",
    },
];

/// Returns all optional environment variables for opt-in music providers (`required: false`).
#[must_use]
pub const fn optional_music_env_vars() -> &'static [OptionalMusicEnvSpec] {
    OPTIONAL_MUSIC_ENV_SPECS
}

/// Returns the exclusion reason if `source` is blocked under 2026 policy (Deezer, FMA).
#[must_use]
pub fn excluded_source_reason(source: &str) -> Option<&'static str> {
    let norm = source.trim().to_ascii_lowercase();
    EXCLUDED_SOURCES
        .iter()
        .find(|(id, _)| *id == norm)
        .map(|(_, reason)| *reason)
}

/// Returns `true` when `source` is excluded (e.g. `"deezer"`, `"fma"`).
#[must_use]
pub fn is_excluded_source(source: &str) -> bool {
    excluded_source_reason(source).is_some()
}

/// Search modality for `bs music`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MusicKind {
    /// Tracks / recordings (MusicBrainz recording + Openverse audio + ListenBrainz).
    #[default]
    Track,
    /// Albums / releases (MusicBrainz release + optional Cover Art Archive enrichment).
    Album,
    /// Artists (MusicBrainz artist + Wikidata / ListenBrainz similar artists).
    Artist,
    /// Plain and synced `.lrc` lyrics (LRCLIB).
    Lyrics,
    /// Live internet radio stations (Radio Browser Public Domain directory).
    Radio,
    /// Release cover art front/back images and thumbnails (Cover Art Archive).
    Cover,
    /// Sound effects (SFX) and ambient audio (Openverse Audio, optional Freesound, discovery links).
    Sfx,
}

impl MusicKind {
    /// Canonical lowercase CLI/JSON identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Track => "track",
            Self::Album => "album",
            Self::Artist => "artist",
            Self::Lyrics => "lyrics",
            Self::Radio => "radio",
            Self::Cover => "cover",
            Self::Sfx => "sfx",
        }
    }

    /// MusicBrainz `/ws/2/{entity}` resource path for this kind.
    #[must_use]
    pub const fn musicbrainz_entity(self) -> &'static str {
        match self {
            Self::Track | Self::Lyrics | Self::Sfx => "recording",
            Self::Album | Self::Cover => "release",
            Self::Artist => "artist",
            Self::Radio => "artist",
        }
    }
}

impl std::fmt::Display for MusicKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for MusicKind {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "track" | "tracks" | "song" | "recording" => Ok(Self::Track),
            "album" | "albums" | "release" => Ok(Self::Album),
            "artist" | "artists" => Ok(Self::Artist),
            "lyric" | "lyrics" | "lrc" => Ok(Self::Lyrics),
            "radio" | "station" | "stations" => Ok(Self::Radio),
            "cover" | "covers" | "art" | "coverart" => Ok(Self::Cover),
            "sfx" | "sound" | "sounds" | "sound_effect" | "sound-effect" | "soundeffect"
            | "ambient" | "foley" => Ok(Self::Sfx),
            other => Err(SocialError::InvalidInput(format!(
                "unknown music kind '{other}' (expected track|album|artist|lyrics|radio|cover|sfx)"
            ))),
        }
    }
}

/// Query parameters for [`search_music`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicQuery {
    /// Free-text search query (or release MBID when `kind == MusicKind::Cover`).
    pub query: String,
    /// Target modality (`track`, `album`, `artist`, `lyrics`, `radio`, `cover`).
    #[serde(default)]
    pub kind: MusicKind,
    /// Optional explicit source override (e.g. `"musicbrainz"`, `"openverse"`, `"lrclib"`,
    /// `"radio_browser"`, `"coverartarchive"`, `"listenbrainz"`, `"wikidata"`,
    /// opt-in `"itunes"`, optional BYOK `"jamendo"` / `"audiodb"`).
    #[serde(default)]
    pub source: Option<String>,
    /// Optional artist name hint (improves exact LRCLIB lyrics lookup).
    #[serde(default)]
    pub artist: Option<String>,
    /// Optional album name hint (improves exact LRCLIB lyrics lookup).
    #[serde(default)]
    pub album: Option<String>,
    /// Optional duration hint in seconds (improves exact LRCLIB lyrics lookup).
    #[serde(default)]
    pub duration_secs: Option<u32>,
    /// Optional Creative Commons license filter for Openverse Audio (e.g. `"cc0"`, `"by"`, `"by-sa"`).
    #[serde(default)]
    pub license: Option<String>,
    /// Optional Openverse Audio license type filter (e.g. `"commercial"`, `"modification"`).
    #[serde(default)]
    pub license_type: Option<String>,
    /// Optional Openverse Audio upstream source filter (`"freesound"`, `"jamendo"`, `"wikimedia_audio"`).
    #[serde(default)]
    pub audio_source: Option<String>,
    /// Maximum items returned per provider / final report.
    #[serde(default = "default_limit")]
    pub limit: usize,
}

const fn default_limit() -> usize {
    10
}

impl MusicQuery {
    /// Creates a new [`MusicQuery`] with sensible defaults (`kind: Track`, `limit: 10`).
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            kind: MusicKind::Track,
            source: None,
            artist: None,
            album: None,
            duration_secs: None,
            license: None,
            license_type: None,
            audio_source: None,
            limit: default_limit(),
        }
    }

    /// Sets the target [`MusicKind`].
    #[must_use]
    pub const fn with_kind(mut self, kind: MusicKind) -> Self {
        self.kind = kind;
        self
    }

    /// Sets an explicit source selector (e.g. `Some("itunes".into())` for opt-in iTunes).
    #[must_use]
    pub fn with_source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// Sets the maximum item count (clamped to `1..=50` during execution).
    #[must_use]
    pub const fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }
}

/// Normalized track, album, or artist record across open music databases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MusicItem {
    /// Canonical title or artist name.
    pub title: String,
    /// Primary artist credit when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    /// Album or release title when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    /// Item modality (`track`, `album`, `artist`, etc.).
    pub kind: MusicKind,
    /// MusicBrainz Identifier (UUID) when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mbid: Option<String>,
    /// International Standard Recording Code when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isrc: Option<String>,
    /// Release year or ISO date prefix when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_date: Option<String>,
    /// Track duration in milliseconds when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// Source provider slug (e.g. `"musicbrainz"`, `"openverse"`, `"listenbrainz"`, `"itunes"`).
    pub source: String,
    /// Authoritative page or resource URL.
    pub url: String,
    /// Direct playable preview or CC audio URL when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_url: Option<String>,
    /// License slug or name (e.g. `"CC0 1.0"`, `"cc0"`, `"by"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    /// License URL when provided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license_url: Option<String>,
    /// Short attribution notice (required for CC-BY / opt-in iTunes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribution: Option<String>,
    /// Tags or genres.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Optional disambiguation or short description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disambiguation: Option<String>,
    /// Candidate quality/relevance score (higher is better).
    pub score: f64,
}

/// Single timestamped line parsed from synced `.lrc` lyrics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LrcLine {
    /// Timestamp offset from start of track in milliseconds.
    pub timestamp_ms: u64,
    /// Lyric text at this timestamp.
    pub text: String,
}

/// Plain and synced `.lrc` lyrics record from LRCLIB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicLyrics {
    /// LRCLIB record ID when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
    /// Track title.
    pub track_name: String,
    /// Artist name.
    pub artist_name: String,
    /// Album name when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album_name: Option<String>,
    /// Track duration in seconds when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_secs: Option<u32>,
    /// `true` when the track is marked instrumental.
    #[serde(default)]
    pub instrumental: bool,
    /// Unsynchronized plain lyrics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plain_lyrics: Option<String>,
    /// Raw synced `.lrc` lyrics text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synced_lyrics: Option<String>,
    /// Parsed timestamped lines derived from `synced_lyrics`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<LrcLine>,
    /// Source provider slug (`"lrclib"`).
    pub source: String,
}

/// Public Domain internet radio station metadata from Radio Browser.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RadioStation {
    /// Radio Browser station UUID.
    pub station_uuid: String,
    /// Station display name.
    pub name: String,
    /// Reported stream URL.
    pub url: String,
    /// Resolved direct stream URL (preferred for playback).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url_resolved: Option<String>,
    /// Station homepage URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    /// Station favicon URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favicon: Option<String>,
    /// Country name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// ISO 3166-1 alpha-2 country code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_code: Option<String>,
    /// Primary broadcast language(s).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Genre/topic tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Stream codec (e.g. `"MP3"`, `"AAC"`, `"OGG"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codec: Option<String>,
    /// Stream bitrate in kbps.
    #[serde(default)]
    pub bitrate: u32,
    /// Community popularity votes.
    #[serde(default)]
    pub votes: u64,
    /// `true` when the stream is HLS.
    #[serde(default)]
    pub hls: bool,
    /// Source provider slug (`"radio_browser"`).
    pub source: String,
}

/// Thumbnail variants returned by Cover Art Archive.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CoverThumbnails {
    /// Legacy small thumbnail URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub small: Option<String>,
    /// Legacy large thumbnail URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub large: Option<String>,
    /// 250px thumbnail URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub px_250: Option<String>,
    /// 500px thumbnail URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub px_500: Option<String>,
    /// 1200px thumbnail URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub px_1200: Option<String>,
}

/// Individual release image entry from Cover Art Archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverImage {
    /// Cover Art Archive image ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Full-resolution image URL.
    pub image_url: String,
    /// `true` when flagged as front cover.
    #[serde(default)]
    pub front: bool,
    /// `true` when flagged as back cover.
    #[serde(default)]
    pub back: bool,
    /// Image type labels (e.g. `["Front"]`, `["Back"]`, `["Booklet"]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<String>,
    /// Optional editor comment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// Thumbnail variants.
    #[serde(default)]
    pub thumbnails: CoverThumbnails,
}

/// Cover Art Archive response envelope for a single MusicBrainz release MBID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverArt {
    /// MusicBrainz release MBID.
    pub mbid: String,
    /// MusicBrainz release URL.
    pub release_url: String,
    /// Preferred front cover URL (if any).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front_url: Option<String>,
    /// Preferred back cover URL (if any).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_url: Option<String>,
    /// All images attached to this release.
    #[serde(default)]
    pub images: Vec<CoverImage>,
    /// Source provider slug (`"coverartarchive"`).
    pub source: String,
}

/// Minimal CC0 1.0 Wikidata entity reference for artist/work enrichment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WikidataEntity {
    /// Q-identifier (e.g. `"Q254"`).
    pub id: String,
    /// Display label.
    pub label: String,
    /// Short description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Canonical Wikidata concept URI.
    pub url: String,
    /// Optional MusicBrainz artist/release ID claim (P434 / P436) if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mbid: Option<String>,
    /// Source license (`"CC0 1.0"`).
    pub license: String,
}

/// Unified report returned by [`search_music`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MusicReport {
    /// Normalized query string.
    pub query: String,
    /// Requested modality.
    pub kind: MusicKind,
    /// Deduplicated and scored music items (tracks, albums, artists).
    #[serde(default)]
    pub items: Vec<MusicItem>,
    /// Plain and synced `.lrc` lyrics results.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lyrics: Vec<MusicLyrics>,
    /// Public Domain radio station results.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stations: Vec<RadioStation>,
    /// Cover Art Archive release artwork results.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub covers: Vec<CoverArt>,
    /// Optional Wikidata CC0 entity references.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wikidata: Vec<WikidataEntity>,
    /// Attribution notices required by any contributing provider (e.g. opt-in iTunes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributions: Vec<String>,
    /// Non-fatal diagnostics from partial provider failures.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<PlatformDiagnostic>,
    /// Total elapsed wall-clock milliseconds.
    pub elapsed_ms: u64,
}

impl MusicReport {
    /// Creates an empty [`MusicReport`] for the given query and modality.
    #[must_use]
    pub fn new(query: impl Into<String>, kind: MusicKind) -> Self {
        Self {
            query: query.into(),
            kind,
            items: Vec::new(),
            lyrics: Vec::new(),
            stations: Vec::new(),
            covers: Vec::new(),
            wikidata: Vec::new(),
            attributions: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
        }
    }
}

/// Async sliding-interval governor enforcing MusicBrainz's 1 req/s rate limit.
pub struct MusicBrainzRateLimiter {
    min_interval: Duration,
    last_call: Mutex<Option<Instant>>,
}

impl MusicBrainzRateLimiter {
    /// Creates a new governor with the specified minimum spacing between requests.
    #[must_use]
    pub const fn new(min_interval: Duration) -> Self {
        Self {
            min_interval,
            last_call: Mutex::const_new(None),
        }
    }

    /// Waits until at least `min_interval` has elapsed since the previous acquisition.
    pub async fn acquire(&self) {
        let mut guard = self.last_call.lock().await;
        if let Some(prev) = *guard {
            let elapsed = prev.elapsed();
            if elapsed < self.min_interval {
                tokio::time::sleep(self.min_interval - elapsed).await;
            }
        }
        *guard = Some(Instant::now());
    }
}

fn global_mb_limiter() -> &'static MusicBrainzRateLimiter {
    static LIMITER: OnceLock<MusicBrainzRateLimiter> = OnceLock::new();
    LIMITER.get_or_init(|| MusicBrainzRateLimiter::new(MUSICBRAINZ_MIN_INTERVAL))
}

/// Builds an SSRF-safe API GET request with the contactable music `User-Agent`.
#[must_use]
pub fn music_api_get(url: impl Into<String>) -> FetchRequest {
    let mut req = api_get(url);
    req.headers
        .retain(|(k, _)| !k.eq_ignore_ascii_case("user-agent"));
    req.headers
        .push(("User-Agent".to_string(), MUSIC_USER_AGENT.to_string()));
    req
}

/// Escapes Lucene special characters for safe MusicBrainz `/ws/2` queries.
#[must_use]
pub fn escape_musicbrainz_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        // Escape two-character boolean operators `&&` and `||`.
        if (ch == '&' || ch == '|') && i + 1 < chars.len() && chars[i + 1] == ch {
            out.push('\\');
            out.push(ch);
            out.push(ch);
            i += 2;
            continue;
        }
        if matches!(
            ch,
            '+' | '-'
                | '!'
                | '('
                | ')'
                | '{'
                | '}'
                | '['
                | ']'
                | '^'
                | '"'
                | '~'
                | '*'
                | '?'
                | ':'
                | '\\'
                | '/'
        ) {
            out.push('\\');
        }
        out.push(ch);
        i += 1;
    }
    out
}

/// Validates a canonical lowercase/uppercase MusicBrainz UUID (`8-4-4-4-12` hex).
#[must_use]
pub fn is_valid_mbid(raw: &str) -> bool {
    let s = raw.trim();
    if s.len() != 36 {
        return false;
    }
    s.bytes().enumerate().all(|(idx, b)| match idx {
        8 | 13 | 18 | 23 => b == b'-',
        _ => b.is_ascii_hexdigit(),
    })
}

/// Normalizes and validates an International Standard Recording Code (ISRC).
///
/// Strips hyphens and whitespace, uppercases, and verifies the 12-character format:
/// 2 ASCII letters (country) + 3 ASCII alphanumerics (registrant) + 7 ASCII digits.
#[must_use]
pub fn normalize_isrc(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let b = cleaned.as_bytes();
    if b.len() != 12 {
        return None;
    }
    let ok = b[0..2].iter().all(u8::is_ascii_alphabetic)
        && b[2..5].iter().all(u8::is_ascii_alphanumeric)
        && b[5..12].iter().all(u8::is_ascii_digit);
    ok.then_some(cleaned)
}

/// Builds a MusicBrainz `/ws/2/{entity}?query=...&fmt=json&limit=...` URL.
#[must_use]
pub fn build_musicbrainz_url(kind: MusicKind, query: &str, limit: usize) -> String {
    let entity = kind.musicbrainz_entity();
    let escaped = escape_musicbrainz_query(query.trim());
    let capped = limit.clamp(1, 25);
    format!(
        "{MUSICBRAINZ_BASE}/{entity}?query={}&fmt=json&limit={capped}",
        encode_param(&escaped)
    )
}

/// Queries MusicBrainz under the global 1 req/s rate-limit governor.
pub async fn search_musicbrainz(
    fetcher: &dyn Fetcher,
    kind: MusicKind,
    query: &str,
    limit: usize,
) -> SocialResult<Vec<MusicItem>> {
    global_mb_limiter().acquire().await;
    let url = build_musicbrainz_url(kind, query, limit);
    let body: Value = fetch_json(fetcher, music_api_get(&url), "musicbrainz").await?;
    Ok(parse_musicbrainz_response(&body, kind, limit))
}

/// Parses MusicBrainz JSON responses (`recordings`, `releases`, or `artists`).
#[must_use]
pub fn parse_musicbrainz_response(body: &Value, kind: MusicKind, limit: usize) -> Vec<MusicItem> {
    let (array_key, entity_path) = match kind.musicbrainz_entity() {
        "recording" => ("recordings", "recording"),
        "release" => ("releases", "release"),
        _ => ("artists", "artist"),
    };
    let Some(entries) = body.get(array_key).and_then(Value::as_array) else {
        return Vec::new();
    };
    entries
        .iter()
        .take(limit.max(1))
        .filter_map(|entry| {
            let mbid = non_empty_str(entry, "id")?;
            let title = non_empty_str(entry, "title").or_else(|| non_empty_str(entry, "name"))?;
            let artist = extract_mb_artist_credit(entry)
                .or_else(|| (entity_path == "artist").then(|| title.clone()));
            let album = if entity_path == "release" {
                Some(title.clone())
            } else {
                entry
                    .get("releases")
                    .and_then(Value::as_array)
                    .and_then(|arr| arr.first())
                    .and_then(|rel| non_empty_str(rel, "title"))
            };
            let release_date = non_empty_str(entry, "first-release-date")
                .or_else(|| non_empty_str(entry, "date"))
                .or_else(|| {
                    entry
                        .get("life-span")
                        .and_then(|ls| non_empty_str(ls, "begin"))
                });
            let duration_ms = entry.get("length").and_then(Value::as_u64);
            let isrc = entry
                .get("isrcs")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_uppercase())
                .filter(|s| !s.is_empty());
            let tags = entry
                .get("tags")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|t| non_empty_str(t, "name"))
                        .take(8)
                        .collect()
                })
                .unwrap_or_default();
            let raw_score = entry.get("score").and_then(Value::as_f64).unwrap_or(50.0);
            let disambiguation = non_empty_str(entry, "disambiguation");

            Some(MusicItem {
                title,
                artist,
                album,
                kind,
                mbid: Some(mbid.clone()),
                isrc,
                release_date,
                duration_ms,
                source: "musicbrainz".to_string(),
                url: format!("https://musicbrainz.org/{entity_path}/{mbid}"),
                audio_url: None,
                license: Some("CC0 1.0".to_string()),
                license_url: Some("https://creativecommons.org/publicdomain/zero/1.0/".to_string()),
                attribution: Some("Metadata from MusicBrainz (CC0).".to_string()),
                tags,
                disambiguation,
                score: (raw_score / 100.0).clamp(0.0, 1.0) * 100.0,
            })
        })
        .collect()
}

fn extract_mb_artist_credit(entry: &Value) -> Option<String> {
    let arr = entry.get("artist-credit").and_then(Value::as_array)?;
    let mut joined = String::new();
    for part in arr {
        let name = non_empty_str(part, "name")
            .or_else(|| part.get("artist").and_then(|a| non_empty_str(a, "name")));
        if let Some(n) = name {
            joined.push_str(&n);
            if let Some(jp) = part.get("joinphrase").and_then(Value::as_str) {
                joined.push_str(jp);
            }
        }
    }
    let trimmed = joined.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Fetches Cover Art Archive JSON for a validated release MBID.
pub async fn fetch_cover_art(fetcher: &dyn Fetcher, mbid: &str) -> SocialResult<CoverArt> {
    let clean = mbid.trim().to_ascii_lowercase();
    if !is_valid_mbid(&clean) {
        return Err(SocialError::InvalidInput(format!(
            "invalid MusicBrainz release MBID '{mbid}' (expected UUID)"
        )));
    }
    let url = format!("{COVERART_BASE}/{clean}");
    let body: Value = fetch_json(fetcher, music_api_get(&url), "coverartarchive").await?;
    Ok(parse_cover_art_response(&clean, &body))
}

/// Parses Cover Art Archive JSON response into [`CoverArt`].
#[must_use]
pub fn parse_cover_art_response(mbid: &str, body: &Value) -> CoverArt {
    let release_url = non_empty_str(body, "release")
        .unwrap_or_else(|| format!("https://musicbrainz.org/release/{mbid}"));
    let images: Vec<CoverImage> = body
        .get("images")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|img| {
                    let image_url = non_empty_str(img, "image")?;
                    let id = img.get("id").and_then(|v| {
                        v.as_str()
                            .map(str::to_string)
                            .or_else(|| v.as_u64().map(|n| n.to_string()))
                    });
                    let front = img.get("front").and_then(Value::as_bool).unwrap_or(false);
                    let back = img.get("back").and_then(Value::as_bool).unwrap_or(false);
                    let types = img
                        .get("types")
                        .and_then(Value::as_array)
                        .map(|t| {
                            t.iter()
                                .filter_map(Value::as_str)
                                .map(str::to_string)
                                .collect()
                        })
                        .unwrap_or_default();
                    let comment = non_empty_str(img, "comment");
                    let thumbs = img.get("thumbnails");
                    let thumbnails = CoverThumbnails {
                        small: thumbs.and_then(|t| non_empty_str(t, "small")),
                        large: thumbs.and_then(|t| non_empty_str(t, "large")),
                        px_250: thumbs.and_then(|t| non_empty_str(t, "250")),
                        px_500: thumbs.and_then(|t| non_empty_str(t, "500")),
                        px_1200: thumbs.and_then(|t| non_empty_str(t, "1200")),
                    };
                    Some(CoverImage {
                        id,
                        image_url,
                        front,
                        back,
                        types,
                        comment,
                        thumbnails,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let front_url = images
        .iter()
        .find(|img| img.front)
        .map(|img| img.image_url.clone());
    let back_url = images
        .iter()
        .find(|img| img.back)
        .map(|img| img.image_url.clone());

    CoverArt {
        mbid: mbid.to_string(),
        release_url,
        front_url,
        back_url,
        images,
        source: "coverartarchive".to_string(),
    }
}

/// Fetches ListenBrainz zero-key popular recordings for an artist MBID.
pub async fn fetch_listenbrainz_popular_recordings(
    fetcher: &dyn Fetcher,
    artist_mbid: &str,
    limit: usize,
) -> SocialResult<Vec<MusicItem>> {
    let clean = artist_mbid.trim().to_ascii_lowercase();
    if !is_valid_mbid(&clean) {
        return Err(SocialError::InvalidInput(format!(
            "invalid artist MBID '{artist_mbid}'"
        )));
    }
    let url = format!("{LISTENBRAINZ_BASE}/popularity/top-recordings-for-artist/{clean}");
    let body: Value = fetch_json(fetcher, music_api_get(&url), "listenbrainz").await?;
    Ok(parse_listenbrainz_popular_recordings(&body, limit))
}

/// Parses ListenBrainz top-recordings-for-artist JSON array.
#[must_use]
pub fn parse_listenbrainz_popular_recordings(body: &Value, limit: usize) -> Vec<MusicItem> {
    let Some(entries) = body.as_array() else {
        return Vec::new();
    };
    entries
        .iter()
        .take(limit.max(1))
        .filter_map(|entry| {
            let mbid = non_empty_str(entry, "recording_mbid")?;
            let title = non_empty_str(entry, "recording_name")?;
            let artist = non_empty_str(entry, "artist_name");
            let album = non_empty_str(entry, "release_name");
            let duration_ms = entry.get("length").and_then(Value::as_u64);
            let listen_count = entry
                .get("total_listen_count")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let score = (listen_count.log10().max(0.0) * 12.0).clamp(10.0, 95.0);
            Some(MusicItem {
                title,
                artist,
                album,
                kind: MusicKind::Track,
                mbid: Some(mbid.clone()),
                isrc: None,
                release_date: None,
                duration_ms,
                source: "listenbrainz".to_string(),
                url: format!("https://musicbrainz.org/recording/{mbid}"),
                audio_url: None,
                license: Some("CC0 1.0".to_string()),
                license_url: Some("https://creativecommons.org/publicdomain/zero/1.0/".to_string()),
                attribution: Some("Popularity stats from ListenBrainz.".to_string()),
                tags: Vec::new(),
                disambiguation: None,
                score,
            })
        })
        .collect()
}

/// Fetches ListenBrainz zero-key similar artists for an artist MBID.
pub async fn fetch_listenbrainz_similar_artists(
    fetcher: &dyn Fetcher,
    artist_mbid: &str,
    limit: usize,
) -> SocialResult<Vec<MusicItem>> {
    let clean = artist_mbid.trim().to_ascii_lowercase();
    if !is_valid_mbid(&clean) {
        return Err(SocialError::InvalidInput(format!(
            "invalid artist MBID '{artist_mbid}'"
        )));
    }
    let url = format!(
        "{LISTENBRAINZ_BASE}/similarity/artists/{clean}?algorithm=session_based_days_7500_session_300_contribution_5_threshold_10_limit_100_filter_True_skip_30"
    );
    let body: Value = fetch_json(fetcher, music_api_get(&url), "listenbrainz").await?;
    Ok(parse_listenbrainz_similar_artists(&body, limit))
}

/// Parses ListenBrainz similar-artists JSON response.
#[must_use]
pub fn parse_listenbrainz_similar_artists(body: &Value, limit: usize) -> Vec<MusicItem> {
    let Some(entries) = body.as_array() else {
        return Vec::new();
    };
    entries
        .iter()
        .take(limit.max(1))
        .filter_map(|entry| {
            let mbid = non_empty_str(entry, "artist_mbid")?;
            let title = non_empty_str(entry, "name")?;
            let sim = entry.get("score").and_then(Value::as_f64).unwrap_or(0.0);
            let normalized = if sim <= 1.0 {
                (sim * 100.0).clamp(0.0, 100.0)
            } else {
                sim.clamp(0.0, 100.0)
            };
            Some(MusicItem {
                title: title.clone(),
                artist: Some(title),
                album: None,
                kind: MusicKind::Artist,
                mbid: Some(mbid.clone()),
                isrc: None,
                release_date: None,
                duration_ms: None,
                source: "listenbrainz".to_string(),
                url: format!("https://musicbrainz.org/artist/{mbid}"),
                audio_url: None,
                license: Some("CC0 1.0".to_string()),
                license_url: Some("https://creativecommons.org/publicdomain/zero/1.0/".to_string()),
                attribution: Some("Similar artists from ListenBrainz.".to_string()),
                tags: Vec::new(),
                disambiguation: non_empty_str(entry, "comment"),
                score: normalized,
            })
        })
        .collect()
}

/// Builds an exact LRCLIB `/api/get` URL.
#[must_use]
pub fn build_lrclib_get_url(
    track_name: &str,
    artist_name: &str,
    album_name: Option<&str>,
    duration_secs: Option<u32>,
) -> String {
    let mut url = format!(
        "{LRCLIB_BASE}/get?track_name={}&artist_name={}",
        encode_param(track_name),
        encode_param(artist_name)
    );
    if let Some(album) = album_name.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str("&album_name=");
        url.push_str(&encode_param(album));
    }
    if let Some(dur) = duration_secs {
        url.push_str(&format!("&duration={dur}"));
    }
    url
}

/// Fetches exact lyrics from LRCLIB `/api/get`.
pub async fn fetch_lyrics_exact(
    fetcher: &dyn Fetcher,
    track_name: &str,
    artist_name: &str,
    album_name: Option<&str>,
    duration_secs: Option<u32>,
) -> SocialResult<MusicLyrics> {
    let url = build_lrclib_get_url(track_name, artist_name, album_name, duration_secs);
    let body: Value = fetch_json(fetcher, music_api_get(&url), "lrclib").await?;
    parse_lrclib_entry(&body).ok_or_else(|| SocialError::Parse {
        source_name: "lrclib".to_string(),
        detail: "missing trackName/artistName in LRCLIB response".to_string(),
    })
}

/// Fuzzy-searches LRCLIB `/api/search`.
pub async fn search_lyrics(
    fetcher: &dyn Fetcher,
    query: &str,
    artist: Option<&str>,
    limit: usize,
) -> SocialResult<Vec<MusicLyrics>> {
    let mut url = format!("{LRCLIB_BASE}/search?q={}", encode_param(query));
    if let Some(a) = artist.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str("&artist_name=");
        url.push_str(&encode_param(a));
    }
    let body: Value = fetch_json(fetcher, music_api_get(&url), "lrclib").await?;
    let Some(entries) = body.as_array() else {
        return Ok(Vec::new());
    };
    Ok(entries
        .iter()
        .take(limit.max(1))
        .filter_map(parse_lrclib_entry)
        .collect())
}

fn parse_lrclib_entry(entry: &Value) -> Option<MusicLyrics> {
    let track_name = non_empty_str(entry, "trackName")?;
    let artist_name = non_empty_str(entry, "artistName")?;
    let album_name = non_empty_str(entry, "albumName");
    let id = entry.get("id").and_then(Value::as_u64);
    let duration_secs = entry
        .get("duration")
        .and_then(Value::as_f64)
        .map(|d| d.round().max(0.0) as u32);
    let instrumental = entry
        .get("instrumental")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let plain_lyrics = non_empty_str(entry, "plainLyrics");
    let synced_lyrics = non_empty_str(entry, "syncedLyrics");
    let lines = synced_lyrics
        .as_deref()
        .map(parse_lrc_lyrics)
        .unwrap_or_default();

    Some(MusicLyrics {
        id,
        track_name,
        artist_name,
        album_name,
        duration_secs,
        instrumental,
        plain_lyrics,
        synced_lyrics,
        lines,
        source: "lrclib".to_string(),
    })
}

/// Parses synced `.lrc` lyrics text into sorted [`LrcLine`] entries.
///
/// Supports `[mm:ss]`, `[mm:ss.xx]`, `[mm:ss.xxx]`, and multiple timestamps on one line.
/// Metadata headers like `[ti:...]`, `[ar:...]`, `[al:...]` are skipped.
#[must_use]
pub fn parse_lrc_lyrics(raw: &str) -> Vec<LrcLine> {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let mut rest = line.trim();
        let mut timestamps = Vec::new();
        while let Some(after_open) = rest.strip_prefix('[') {
            let Some(close_idx) = after_open.find(']') else {
                break;
            };
            let tag = &after_open[..close_idx];
            if let Some(ms) = parse_lrc_timestamp(tag) {
                timestamps.push(ms);
                rest = after_open[close_idx + 1..].trim_start();
            } else {
                // Metadata tag (e.g. [ar:Artist]) — skip the whole line.
                timestamps.clear();
                break;
            }
        }
        if timestamps.is_empty() {
            continue;
        }
        let text = rest.trim().to_string();
        for timestamp_ms in timestamps {
            lines.push(LrcLine {
                timestamp_ms,
                text: text.clone(),
            });
        }
    }
    lines.sort_by_key(|l| l.timestamp_ms);
    lines
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let (mins_str, sec_part) = tag.split_once(':')?;
    let mins: u64 = mins_str.trim().parse().ok()?;
    let (secs, millis) = if let Some((s, frac)) = sec_part.split_once('.') {
        let secs: u64 = s.trim().parse().ok()?;
        let frac = frac.trim();
        if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let ms = match frac.len() {
            1 => frac.parse::<u64>().ok()? * 100,
            2 => frac.parse::<u64>().ok()? * 10,
            _ => frac[..3].parse::<u64>().ok()?,
        };
        (secs, ms)
    } else {
        (sec_part.trim().parse::<u64>().ok()?, 0)
    };
    if secs >= 60 {
        return None;
    }
    Some(mins * 60_000 + secs * 1_000 + millis)
}

/// Returns the Radio Browser mirror pool shuffled with Fisher-Yates (zero external RNG deps).
#[must_use]
pub fn shuffled_radio_mirrors() -> Vec<&'static str> {
    let mut mirrors: Vec<&'static str> = RADIO_BROWSER_MIRRORS.to_vec();
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(seed);
    seed ^= hasher.finish();
    for i in (1..mirrors.len()).rev() {
        // SplitMix64 step for uniform index selection.
        seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        let j = (z as usize) % (i + 1);
        mirrors.swap(i, j);
    }
    mirrors
}

/// Searches Radio Browser trying shuffled mirrors until one succeeds.
pub async fn search_radio_stations(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
) -> SocialResult<Vec<RadioStation>> {
    let capped = limit.clamp(1, 50);
    let encoded = encode_param(query);
    let mut last_err: Option<SocialError> = None;
    for mirror in shuffled_radio_mirrors() {
        let url = format!(
            "{mirror}/json/stations/search?name={encoded}&limit={capped}&hidebroken=true&order=votes&reverse=true"
        );
        match fetch_json::<Value>(fetcher, music_api_get(&url), "radio_browser").await {
            Ok(body) => return Ok(parse_radio_browser_response(&body, capped)),
            Err(err) => last_err = Some(err),
        }
    }
    Err(last_err.unwrap_or_else(|| SocialError::Parse {
        source_name: "radio_browser".to_string(),
        detail: "no Radio Browser mirrors available".to_string(),
    }))
}

/// Parses Radio Browser JSON array into [`RadioStation`] entries.
#[must_use]
pub fn parse_radio_browser_response(body: &Value, limit: usize) -> Vec<RadioStation> {
    let Some(entries) = body.as_array() else {
        return Vec::new();
    };
    entries
        .iter()
        .take(limit.max(1))
        .filter_map(|entry| {
            let station_uuid = non_empty_str(entry, "stationuuid")?;
            let name = non_empty_str(entry, "name")?;
            let raw_url = non_empty_str(entry, "url")?;
            if validate_public_http_url(&raw_url).is_err() {
                return None;
            }
            let url_resolved = non_empty_str(entry, "url_resolved")
                .filter(|u| validate_public_http_url(u).is_ok());
            let tags = non_empty_str(entry, "tags")
                .map(|raw| {
                    raw.split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .take(8)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            Some(RadioStation {
                station_uuid,
                name,
                url: raw_url,
                url_resolved,
                homepage: non_empty_str(entry, "homepage"),
                favicon: non_empty_str(entry, "favicon"),
                country: non_empty_str(entry, "country"),
                country_code: non_empty_str(entry, "countrycode"),
                language: non_empty_str(entry, "language"),
                tags,
                codec: non_empty_str(entry, "codec"),
                bitrate: entry.get("bitrate").and_then(Value::as_u64).unwrap_or(0) as u32,
                votes: entry.get("votes").and_then(Value::as_u64).unwrap_or(0),
                hls: entry.get("hls").and_then(Value::as_u64).unwrap_or(0) == 1,
                source: "radio_browser".to_string(),
            })
        })
        .collect()
}

/// Builds a Wikidata CC0 1.0 entity search URL.
#[must_use]
pub fn build_wikidata_search_url(query: &str, limit: usize) -> String {
    let capped = limit.clamp(1, 20);
    format!(
        "{WIKIDATA_API_BASE}?action=wbsearchentities&search={}&language=en&format=json&limit={capped}",
        encode_param(query)
    )
}

/// Builds a Wikidata CC0 1.0 entity JSON URL by Q-ID (e.g. `"Q254"`).
#[must_use]
pub fn build_wikidata_entity_url(qid: &str) -> String {
    let clean = qid.trim().to_ascii_uppercase();
    format!("https://www.wikidata.org/wiki/Special:EntityData/{clean}.json")
}

/// Fetches Wikidata CC0 entity search results.
pub async fn search_wikidata_entities(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
) -> SocialResult<Vec<WikidataEntity>> {
    let url = build_wikidata_search_url(query, limit);
    let body: Value = fetch_json(fetcher, music_api_get(&url), "wikidata").await?;
    Ok(parse_wikidata_search(&body, limit))
}

/// Parses Wikidata `wbsearchentities` JSON into [`WikidataEntity`] items.
#[must_use]
pub fn parse_wikidata_search(body: &Value, limit: usize) -> Vec<WikidataEntity> {
    let Some(entries) = body.get("search").and_then(Value::as_array) else {
        return Vec::new();
    };
    entries
        .iter()
        .take(limit.max(1))
        .filter_map(|entry| {
            let id = non_empty_str(entry, "id")?;
            let label = non_empty_str(entry, "label")?;
            let url = non_empty_str(entry, "concepturi")
                .unwrap_or_else(|| format!("https://www.wikidata.org/entity/{id}"));
            Some(WikidataEntity {
                id,
                label,
                description: non_empty_str(entry, "description"),
                url,
                mbid: None,
                license: "CC0 1.0".to_string(),
            })
        })
        .collect()
}

/// Parses a single Wikidata `Special:EntityData/{QID}.json` entity record, extracting
/// P434 (MusicBrainz artist ID) or P436 (MusicBrainz release group ID) when present.
#[must_use]
pub fn parse_wikidata_entity(qid: &str, body: &Value) -> Option<WikidataEntity> {
    let clean = qid.trim().to_ascii_uppercase();
    let entity = body.get("entities")?.get(&clean)?;
    let label = entity
        .get("labels")
        .and_then(|l| l.get("en"))
        .and_then(|en| non_empty_str(en, "value"))
        .unwrap_or_else(|| clean.clone());
    let description = entity
        .get("descriptions")
        .and_then(|d| d.get("en"))
        .and_then(|en| non_empty_str(en, "value"));
    let mbid = extract_wikidata_string_claim(entity, "P434")
        .or_else(|| extract_wikidata_string_claim(entity, "P436"));
    Some(WikidataEntity {
        id: clean.clone(),
        label,
        description,
        url: format!("https://www.wikidata.org/entity/{clean}"),
        mbid,
        license: "CC0 1.0".to_string(),
    })
}

fn extract_wikidata_string_claim(entity: &Value, property: &str) -> Option<String> {
    entity
        .get("claims")?
        .get(property)?
        .as_array()?
        .first()?
        .get("mainsnak")?
        .get("datavalue")?
        .get("value")?
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Parsed `x-ratelimit-*` headers reported by Openverse Audio.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OpenverseRateLimit {
    /// Configured rate-limit ceiling (`x-ratelimit-limit`), when numeric.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Remaining requests in the current window (`x-ratelimit-remaining`), when numeric.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remaining: Option<u32>,
    /// Raw `x-ratelimit-limit` header value (e.g. `"20/minute"` or `"200/day"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_header: Option<String>,
}

/// Extracts polite rate-limit metadata from Openverse response headers.
#[must_use]
pub fn parse_openverse_rate_limit(headers: &[(String, String)]) -> Option<OpenverseRateLimit> {
    let raw_limit = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("x-ratelimit-limit"))
        .map(|(_, v)| v.trim().to_string())
        .filter(|s| !s.is_empty());
    let remaining = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("x-ratelimit-remaining"))
        .and_then(|(_, v)| v.trim().parse::<u32>().ok());
    if raw_limit.is_none() && remaining.is_none() {
        return None;
    }
    let limit = raw_limit
        .as_deref()
        .and_then(|s| s.split('/').next())
        .and_then(|n| n.trim().parse::<u32>().ok());
    Some(OpenverseRateLimit {
        limit,
        remaining,
        raw_header: raw_limit,
    })
}

/// Builds an Openverse Audio search URL with optional CC license filter (`"cc0"`, `"by"`, `"by-sa"`).
#[must_use]
pub fn build_openverse_audio_url(query: &str, license: Option<&str>, limit: usize) -> String {
    build_openverse_audio_url_filtered(query, license, None, None, limit)
}

/// Builds an Openverse Audio search URL with optional `license`, `license_type` (`"commercial"`),
/// and upstream `source` (`"freesound"`, `"jamendo"`, `"wikimedia_audio"`) filters.
#[must_use]
pub fn build_openverse_audio_url_filtered(
    query: &str,
    license: Option<&str>,
    license_type: Option<&str>,
    source: Option<&str>,
    limit: usize,
) -> String {
    let capped = limit.clamp(1, 50);
    let mut url = format!(
        "{OPENVERSE_AUDIO_BASE}?q={}&page_size={capped}",
        encode_param(query)
    );
    if let Some(lic) = license.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str("&license=");
        url.push_str(&encode_param(&lic.to_ascii_lowercase()));
    }
    if let Some(lt) = license_type.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str("&license_type=");
        url.push_str(&encode_param(&lt.to_ascii_lowercase()));
    }
    if let Some(src) = source.map(str::trim).filter(|s| !s.is_empty()) {
        let valid: Vec<String> = src
            .split(',')
            .map(|part| part.trim().to_ascii_lowercase())
            .filter(|part| OPENVERSE_AUDIO_SOURCES.contains(&part.as_str()))
            .collect();
        if !valid.is_empty() {
            url.push_str("&source=");
            url.push_str(&encode_param(&valid.join(",")));
        }
    }
    url
}

/// Searches Openverse Audio for CC0 / CC-BY open-licensed tracks and audio clips.
pub async fn search_openverse_audio(
    fetcher: &dyn Fetcher,
    query: &str,
    license: Option<&str>,
    limit: usize,
) -> SocialResult<Vec<MusicItem>> {
    let (items, _) = search_openverse_audio_filtered(
        fetcher,
        query,
        license,
        None,
        None,
        MusicKind::Track,
        limit,
    )
    .await?;
    Ok(items)
}

/// Searches Openverse Audio with `license`, `license_type`, and `source` filters,
/// returning both normalized items and parsed `x-ratelimit-*` metadata.
pub async fn search_openverse_audio_filtered(
    fetcher: &dyn Fetcher,
    query: &str,
    license: Option<&str>,
    license_type: Option<&str>,
    source: Option<&str>,
    kind: MusicKind,
    limit: usize,
) -> SocialResult<(Vec<MusicItem>, Option<OpenverseRateLimit>)> {
    let mut url = build_openverse_audio_url_filtered(query, license, license_type, source, limit);
    if kind == MusicKind::Sfx && !url.contains("category=") {
        url.push_str("&category=sound_effect");
    }
    let resp = fetcher.fetch(music_api_get(&url)).await?;
    check_status(&resp, "openverse_audio")?;
    let rate_limit = parse_openverse_rate_limit(&resp.headers);
    let body: Value = serde_json::from_slice(&resp.body).map_err(|e| SocialError::Parse {
        source_name: "openverse_audio".to_string(),
        detail: e.to_string(),
    })?;
    Ok((
        parse_openverse_audio_response_with_kind(&body, kind, limit),
        rate_limit,
    ))
}

/// Parses Openverse `/v1/audio/` JSON response into [`MusicItem`] entries (`MusicKind::Track`).
#[must_use]
pub fn parse_openverse_audio_response(body: &Value, limit: usize) -> Vec<MusicItem> {
    parse_openverse_audio_response_with_kind(body, MusicKind::Track, limit)
}

/// Parses Openverse `/v1/audio/` JSON response into [`MusicItem`] entries tagged with `kind`.
#[must_use]
pub fn parse_openverse_audio_response_with_kind(
    body: &Value,
    kind: MusicKind,
    limit: usize,
) -> Vec<MusicItem> {
    let Some(entries) = body.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    entries
        .iter()
        .take(limit.max(1))
        .filter_map(|entry| {
            let title = non_empty_str(entry, "title")?;
            let url = non_empty_str(entry, "foreign_landing_url")
                .or_else(|| non_empty_str(entry, "url"))?;
            let audio_url = non_empty_str(entry, "url");
            let artist = non_empty_str(entry, "creator");
            let duration_ms = entry.get("duration").and_then(Value::as_u64);
            let license = non_empty_str(entry, "license");
            let license_url = non_empty_str(entry, "license_url");
            let attribution = non_empty_str(entry, "attribution").map(|a| truncate_chars(&a, 240));
            let tags = entry
                .get("tags")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|t| non_empty_str(t, "name"))
                        .take(8)
                        .collect()
                })
                .unwrap_or_default();
            Some(MusicItem {
                title,
                artist,
                album: None,
                kind,
                mbid: None,
                isrc: None,
                release_date: None,
                duration_ms,
                source: "openverse".to_string(),
                url,
                audio_url,
                license,
                license_url,
                attribution,
                tags,
                disambiguation: non_empty_str(entry, "source"),
                score: 55.0,
            })
        })
        .collect()
}

/// Builds a BBC Sound Effects discovery item with the mandatory non-commercial **RemArc** warning.
#[must_use]
pub fn build_bbc_sfx_discovery_item(query: &str) -> MusicItem {
    let clean = query.trim();
    MusicItem {
        title: format!("BBC Sound Effects (search link): {clean}"),
        artist: Some("BBC".to_string()),
        album: None,
        kind: MusicKind::Sfx,
        mbid: None,
        isrc: None,
        release_date: None,
        duration_ms: None,
        source: "bbc_sfx".to_string(),
        url: format!("{BBC_SFX_SEARCH_BASE}?q={}", encode_param(clean)),
        audio_url: None,
        license: Some("RemArc (non-commercial only)".to_string()),
        license_url: Some("https://sound-effects.bbcrewind.co.uk/licensing".to_string()),
        attribution: Some(BBC_REMARC_LICENSE_WARNING.to_string()),
        tags: vec![
            "sfx".to_string(),
            "search-link".to_string(),
            "bbc".to_string(),
            "remarc".to_string(),
            "non-commercial".to_string(),
        ],
        disambiguation: Some(
            "Search URL (not a direct audio file). Personal, educational, and research use only — not cleared for commercial use."
                .to_string(),
        ),
        score: 40.0,
    }
}

/// Builds royalty-free SFX and transcript-indexed podcast/radio discovery items
/// (BBC Sound Effects with RemArc warning, Mixkit, Pixabay, and Open Audio Search).
#[must_use]
pub fn build_sfx_discovery_items(query: &str) -> Vec<MusicItem> {
    let clean = query.trim();
    let encoded = encode_param(clean);
    vec![
        build_bbc_sfx_discovery_item(clean),
        MusicItem {
            title: format!("Mixkit Free Sound Effects: {clean}"),
            artist: Some("Mixkit".to_string()),
            album: None,
            kind: MusicKind::Sfx,
            mbid: None,
            isrc: None,
            release_date: None,
            duration_ms: None,
            source: "mixkit".to_string(),
            url: format!("{MIXKIT_SFX_BASE}?q={encoded}"),
            audio_url: None,
            license: Some("Mixkit Sound Effects Free License".to_string()),
            license_url: Some("https://mixkit.co/license/".to_string()),
            attribution: Some(
                "Royalty-free, attribution-free sound effects discovery.".to_string(),
            ),
            tags: vec![
                "sfx".to_string(),
                "royalty-free".to_string(),
                "attribution-free".to_string(),
            ],
            disambiguation: Some("Attribution-free SFX discovery link.".to_string()),
            score: 38.0,
        },
        MusicItem {
            title: format!("Pixabay Sound Effects: {clean}"),
            artist: Some("Pixabay".to_string()),
            album: None,
            kind: MusicKind::Sfx,
            mbid: None,
            isrc: None,
            release_date: None,
            duration_ms: None,
            source: "pixabay_sfx".to_string(),
            url: format!("{PIXABAY_SFX_BASE}{encoded}/"),
            audio_url: None,
            license: Some("Pixabay Content License".to_string()),
            license_url: Some("https://pixabay.com/service/license-summary/".to_string()),
            attribution: Some(
                "Royalty-free, attribution-free sound effects discovery.".to_string(),
            ),
            tags: vec![
                "sfx".to_string(),
                "royalty-free".to_string(),
                "attribution-free".to_string(),
            ],
            disambiguation: Some("Attribution-free SFX discovery link.".to_string()),
            score: 37.0,
        },
        MusicItem {
            title: format!("Open Audio Search (Podcasts & Radio): {clean}"),
            artist: Some("Open Audio Search".to_string()),
            album: None,
            kind: MusicKind::Sfx,
            mbid: None,
            isrc: None,
            release_date: None,
            duration_ms: None,
            source: "open_audio_search".to_string(),
            url: format!("{OPEN_AUDIO_SEARCH_BASE}?q={encoded}"),
            audio_url: None,
            license: Some("Open source index".to_string()),
            license_url: None,
            attribution: Some(
                "Open-source transcript-indexed podcast and radio discovery link.".to_string(),
            ),
            tags: vec![
                "open-source".to_string(),
                "transcript-indexed".to_string(),
                "podcast".to_string(),
                "radio".to_string(),
            ],
            disambiguation: Some("Transcript-indexed podcast/radio discovery.".to_string()),
            score: 36.0,
        },
    ]
}

/// Builds a Freesound API v2 text search URL.
#[must_use]
pub fn build_freesound_url(query: &str, limit: usize) -> String {
    let capped = limit.clamp(1, 50);
    format!(
        "{FREESOUND_API_BASE}?query={}&page_size={capped}&fields=id,name,username,url,license,duration,tags,previews",
        encode_param(query)
    )
}

/// Optional Freesound API v2 adapter (uses user-supplied `FREESOUND_API_KEY`, `required: false`).
pub async fn search_freesound_with_key(
    fetcher: &dyn Fetcher,
    query: &str,
    api_key: &str,
    limit: usize,
) -> SocialResult<Vec<MusicItem>> {
    let url = build_freesound_url(query, limit);
    let mut req = music_api_get(&url);
    req.headers.push((
        "Authorization".to_string(),
        format!("Token {}", api_key.trim()),
    ));
    let body: Value = fetch_json(fetcher, req, "freesound").await?;
    Ok(parse_freesound_response(&body, limit))
}

/// Parses Freesound API v2 JSON results into [`MusicItem`] entries (`MusicKind::Sfx`).
#[must_use]
pub fn parse_freesound_response(body: &Value, limit: usize) -> Vec<MusicItem> {
    let Some(entries) = body.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    entries
        .iter()
        .take(limit.max(1))
        .filter_map(|entry| {
            let title = non_empty_str(entry, "name")?;
            let id = entry.get("id").and_then(|v| {
                v.as_u64()
                    .map(|n| n.to_string())
                    .or_else(|| v.as_str().map(str::to_string))
            });
            let url = non_empty_str(entry, "url").or_else(|| {
                id.as_deref()
                    .map(|i| format!("https://freesound.org/s/{i}/"))
            })?;
            let audio_url = entry.get("previews").and_then(|p| {
                non_empty_str(p, "preview-hq-mp3").or_else(|| non_empty_str(p, "preview-lq-mp3"))
            });
            let duration_ms = entry
                .get("duration")
                .and_then(Value::as_f64)
                .map(|s| (s.max(0.0) * 1000.0).round() as u64);
            let license_url = non_empty_str(entry, "license");
            let tags = entry
                .get("tags")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .take(8)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            Some(MusicItem {
                title,
                artist: non_empty_str(entry, "username"),
                album: None,
                kind: MusicKind::Sfx,
                mbid: None,
                isrc: None,
                release_date: None,
                duration_ms,
                source: "freesound".to_string(),
                url,
                audio_url,
                license: license_url.clone(),
                license_url,
                attribution: Some("Sound effect via Freesound (optional API key).".to_string()),
                tags,
                disambiguation: None,
                score: 58.0,
            })
        })
        .collect()
}

/// Opt-in iTunes Search adapter (never called unless `query.source == Some("itunes")`).
pub async fn search_itunes_opt_in(
    fetcher: &dyn Fetcher,
    query: &str,
    kind: MusicKind,
    limit: usize,
) -> SocialResult<Vec<MusicItem>> {
    let entity = match kind {
        MusicKind::Album => "album",
        MusicKind::Artist => "musicArtist",
        _ => "song",
    };
    let capped = limit.clamp(1, 50);
    let url = format!(
        "{ITUNES_SEARCH_BASE}?term={}&entity={entity}&limit={capped}",
        encode_param(query)
    );
    let body: Value = fetch_json(fetcher, music_api_get(&url), "itunes").await?;
    Ok(parse_itunes_response(&body, kind, limit))
}

/// Parses Apple iTunes Search API JSON with required attribution.
#[must_use]
pub fn parse_itunes_response(body: &Value, kind: MusicKind, limit: usize) -> Vec<MusicItem> {
    let Some(entries) = body.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    entries
        .iter()
        .take(limit.max(1))
        .filter_map(|entry| {
            let title = non_empty_str(entry, "trackName")
                .or_else(|| non_empty_str(entry, "collectionName"))
                .or_else(|| non_empty_str(entry, "artistName"))?;
            let url = non_empty_str(entry, "trackViewUrl")
                .or_else(|| non_empty_str(entry, "collectionViewUrl"))
                .or_else(|| non_empty_str(entry, "artistLinkUrl"))?;
            Some(MusicItem {
                title,
                artist: non_empty_str(entry, "artistName"),
                album: non_empty_str(entry, "collectionName"),
                kind,
                mbid: None,
                isrc: None,
                release_date: non_empty_str(entry, "releaseDate")
                    .map(|d| d.chars().take(10).collect()),
                duration_ms: entry.get("trackTimeMillis").and_then(Value::as_u64),
                source: "itunes".to_string(),
                url,
                audio_url: non_empty_str(entry, "previewUrl"),
                license: Some("Apple proprietary (opt-in preview)".to_string()),
                license_url: None,
                attribution: Some(APPLE_ITUNES_ATTRIBUTION.to_string()),
                tags: non_empty_str(entry, "primaryGenreName")
                    .into_iter()
                    .collect(),
                disambiguation: None,
                score: 50.0,
            })
        })
        .collect()
}

/// Optional Jamendo adapter (uses user-provided `JAMENDO_CLIENT_ID` only when explicitly requested).
pub async fn search_jamendo_with_key(
    fetcher: &dyn Fetcher,
    query: &str,
    client_id: &str,
    limit: usize,
) -> SocialResult<Vec<MusicItem>> {
    let capped = limit.clamp(1, 50);
    let url = format!(
        "{JAMENDO_API_BASE}?client_id={}&format=json&limit={capped}&search={}",
        encode_param(client_id),
        encode_param(query)
    );
    let body: Value = fetch_json(fetcher, music_api_get(&url), "jamendo").await?;
    let Some(entries) = body.get("results").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(entries
        .iter()
        .take(capped)
        .filter_map(|entry| {
            let title = non_empty_str(entry, "name")?;
            let url = non_empty_str(entry, "shareurl")?;
            Some(MusicItem {
                title,
                artist: non_empty_str(entry, "artist_name"),
                album: non_empty_str(entry, "album_name"),
                kind: MusicKind::Track,
                mbid: None,
                isrc: None,
                release_date: non_empty_str(entry, "releasedate"),
                duration_ms: entry
                    .get("duration")
                    .and_then(Value::as_u64)
                    .map(|s| s * 1000),
                source: "jamendo".to_string(),
                url,
                audio_url: non_empty_str(entry, "audio"),
                license: non_empty_str(entry, "license_ccurl"),
                license_url: non_empty_str(entry, "license_ccurl"),
                attribution: Some("Creative Commons audio via Jamendo (optional key).".to_string()),
                tags: Vec::new(),
                disambiguation: None,
                score: 52.0,
            })
        })
        .collect())
}

/// Optional TheAudioDB adapter (uses user-provided `AUDIODB_KEY` only when explicitly requested).
pub async fn search_audiodb_with_key(
    fetcher: &dyn Fetcher,
    query: &str,
    api_key: &str,
    limit: usize,
) -> SocialResult<Vec<MusicItem>> {
    let url = format!(
        "{AUDIODB_API_BASE}/{}/search.php?s={}",
        encode_param(api_key),
        encode_param(query)
    );
    let body: Value = fetch_json(fetcher, music_api_get(&url), "audiodb").await?;
    let Some(entries) = body.get("artists").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(entries
        .iter()
        .take(limit.clamp(1, 20))
        .filter_map(|entry| {
            let title = non_empty_str(entry, "strArtist")?;
            let id = non_empty_str(entry, "idArtist").unwrap_or_default();
            let mbid = non_empty_str(entry, "strMusicBrainzID");
            Some(MusicItem {
                title: title.clone(),
                artist: Some(title),
                album: None,
                kind: MusicKind::Artist,
                mbid,
                isrc: None,
                release_date: non_empty_str(entry, "intFormedYear"),
                duration_ms: None,
                source: "audiodb".to_string(),
                url: format!("https://www.theaudiodb.com/artist/{id}"),
                audio_url: None,
                license: None,
                license_url: None,
                attribution: Some("Metadata from TheAudioDB (optional key).".to_string()),
                tags: non_empty_str(entry, "strGenre").into_iter().collect(),
                disambiguation: non_empty_str(entry, "strCountry"),
                score: 52.0,
            })
        })
        .collect())
}

/// Computes a deterministic candidate quality/relevance score for a [`MusicItem`].
#[must_use]
pub fn score_music_candidate(item: &MusicItem, query: &str) -> f64 {
    let q = query.trim().to_ascii_lowercase();
    let title = item.title.to_ascii_lowercase();
    let mut score = item.score.clamp(0.0, 100.0) * 0.5;
    if !q.is_empty() {
        if title == q {
            score += 35.0;
        } else if title.contains(&q) {
            score += 20.0;
        } else {
            let q_tokens: Vec<&str> = q.split_whitespace().collect();
            if !q_tokens.is_empty() {
                let matched = q_tokens
                    .iter()
                    .filter(|t| {
                        title.contains(*t)
                            || item
                                .artist
                                .as_deref()
                                .is_some_and(|a| a.to_ascii_lowercase().contains(*t))
                    })
                    .count();
                score += (matched as f64 / q_tokens.len() as f64) * 18.0;
            }
        }
    }
    if item.mbid.is_some() {
        score += 10.0;
    }
    if item.isrc.is_some() {
        score += 6.0;
    }
    if item.audio_url.is_some() {
        score += 5.0;
    }
    if item
        .license
        .as_deref()
        .is_some_and(|l| l.to_ascii_lowercase().contains("cc0"))
    {
        score += 4.0;
    }
    if item.kind == MusicKind::Sfx {
        let src_lower = item.source.to_ascii_lowercase();
        let is_freesound = src_lower.contains("freesound");
        let is_jamendo = src_lower.contains("jamendo");
        if is_freesound {
            score += 15.0;
        }
        if let Some(dur_ms) = item.duration_ms {
            if dur_ms <= 30_000 {
                score += 10.0;
            } else if dur_ms <= 60_000 {
                score += 4.0;
            } else if is_jamendo {
                score -= 25.0;
            } else if dur_ms > 120_000 {
                score -= 10.0;
            }
        }
    }
    score
}

/// Deduplicates music items by MBID, then ISRC, then normalized `(title, artist)`, keeping the
/// highest-scored representative and sorting descending by score.
#[must_use]
pub fn dedup_and_score_music_items(
    items: Vec<MusicItem>,
    query: &str,
    limit: usize,
) -> Vec<MusicItem> {
    let mut best_idx_by_key: HashMap<String, usize> = HashMap::new();
    let mut deduped: Vec<MusicItem> = Vec::new();

    for mut item in items {
        item.score = score_music_candidate(&item, query);
        let keys = item_dedup_keys(&item);
        let existing = keys.iter().find_map(|k| best_idx_by_key.get(k).copied());

        if let Some(idx) = existing {
            if item.score > deduped[idx].score {
                // Preserve useful fields from the lower-scored duplicate.
                if item.audio_url.is_none() {
                    item.audio_url = deduped[idx].audio_url.clone();
                }
                if item.isrc.is_none() {
                    item.isrc = deduped[idx].isrc.clone();
                }
                if item.mbid.is_none() {
                    item.mbid = deduped[idx].mbid.clone();
                }
                deduped[idx] = item;
            } else {
                if deduped[idx].audio_url.is_none() {
                    deduped[idx].audio_url = item.audio_url;
                }
                if deduped[idx].isrc.is_none() {
                    deduped[idx].isrc = item.isrc;
                }
                if deduped[idx].mbid.is_none() {
                    deduped[idx].mbid = item.mbid;
                }
            }
            for k in keys {
                best_idx_by_key.entry(k).or_insert(idx);
            }
        } else {
            let idx = deduped.len();
            deduped.push(item);
            for k in keys {
                best_idx_by_key.insert(k, idx);
            }
        }
    }

    deduped.sort_by(|a, b| b.score.total_cmp(&a.score));
    if limit > 0 && deduped.len() > limit {
        deduped.truncate(limit);
    }
    deduped
}

fn item_dedup_keys(item: &MusicItem) -> Vec<String> {
    let mut keys = Vec::new();
    if let Some(mbid) = item
        .mbid
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        keys.push(format!("mbid:{}", mbid.to_ascii_lowercase()));
    }
    if let Some(isrc) = item
        .isrc
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        keys.push(format!("isrc:{}", isrc.to_ascii_uppercase()));
    }
    let norm_title = item.title.trim().to_ascii_lowercase();
    let norm_artist = item
        .artist
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if !norm_title.is_empty() {
        keys.push(format!("ta:{norm_title}|{norm_artist}"));
    }
    keys
}

/// Executes a zero-key music search across the open CC0/CC-BY backbone (and opt-in providers
/// only when explicitly requested via `query.source`).
pub async fn search_music(
    fetcher: Arc<dyn Fetcher>,
    query: MusicQuery,
) -> SocialResult<MusicReport> {
    let started = Instant::now();
    let q = query.query.trim();
    if q.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    if query.limit == 0 {
        return Ok(MusicReport::new(q, query.kind));
    }

    let limit = query.limit.clamp(1, 50);
    let mut report = MusicReport::new(q, query.kind);

    if let Some(src) = query
        .source
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(reason) = excluded_source_reason(src) {
            return Err(SocialError::InvalidInput(reason.to_string()));
        }
        return dispatch_explicit_source(fetcher, &query, src, limit, started, report).await;
    }

    match query.kind {
        MusicKind::Radio => match search_radio_stations(fetcher.as_ref(), q, limit).await {
            Ok(stations) => report.stations = stations,
            Err(err) => report
                .warnings
                .push(error_to_diagnostic("radio_browser", err)),
        },
        MusicKind::Cover => {
            if is_valid_mbid(q) {
                match fetch_cover_art(fetcher.as_ref(), q).await {
                    Ok(cover) => report.covers.push(cover),
                    Err(err) => report
                        .warnings
                        .push(error_to_diagnostic("coverartarchive", err)),
                }
            } else {
                match search_musicbrainz(fetcher.as_ref(), MusicKind::Album, q, limit).await {
                    Ok(albums) => {
                        let first_mbid = albums.first().and_then(|a| a.mbid.clone());
                        report.items = dedup_and_score_music_items(albums, q, limit);
                        if let Some(mbid) = first_mbid {
                            match fetch_cover_art(fetcher.as_ref(), &mbid).await {
                                Ok(cover) => report.covers.push(cover),
                                Err(err) => report
                                    .warnings
                                    .push(error_to_diagnostic("coverartarchive", err)),
                            }
                        }
                    }
                    Err(err) => report.warnings.push(musicbrainz_error_diagnostic(err)),
                }
            }
        }
        MusicKind::Lyrics => {
            let mut got_exact = false;
            if let Some(artist) = query
                .artist
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                match fetch_lyrics_exact(
                    fetcher.as_ref(),
                    q,
                    artist,
                    query.album.as_deref(),
                    query.duration_secs,
                )
                .await
                {
                    Ok(lyr) => {
                        report.lyrics.push(lyr);
                        got_exact = true;
                    }
                    Err(err) => report.warnings.push(error_to_diagnostic("lrclib", err)),
                }
            }
            if !got_exact {
                match search_lyrics(fetcher.as_ref(), q, query.artist.as_deref(), limit).await {
                    Ok(found) => report.lyrics.extend(found),
                    Err(err) => report.warnings.push(error_to_diagnostic("lrclib", err)),
                }
            }
        }
        MusicKind::Track => {
            let mut set = JoinSet::new();
            let f_mb = Arc::clone(&fetcher);
            let q_mb = q.to_string();
            set.spawn(async move {
                (
                    "musicbrainz",
                    search_musicbrainz(f_mb.as_ref(), MusicKind::Track, &q_mb, limit).await,
                )
            });

            let f_ov = Arc::clone(&fetcher);
            let q_ov = q.to_string();
            let lic = query.license.clone();
            set.spawn(async move {
                (
                    "openverse_audio",
                    search_openverse_audio(f_ov.as_ref(), &q_ov, lic.as_deref(), limit).await,
                )
            });

            let mut collected = Vec::new();
            while let Some(joined) = set.join_next().await {
                match joined {
                    Ok((_src, Ok(items))) => collected.extend(items),
                    Ok(("musicbrainz", Err(err))) => {
                        report.warnings.push(musicbrainz_error_diagnostic(err));
                    }
                    Ok((src, Err(err))) => report.warnings.push(error_to_diagnostic(src, err)),
                    Err(err) => report.warnings.push(PlatformDiagnostic::SourceError {
                        platform: "music".to_string(),
                        detail: err.to_string(),
                    }),
                }
            }
            report.items = dedup_and_score_music_items(collected, q, limit);
        }
        MusicKind::Album => {
            match search_musicbrainz(fetcher.as_ref(), MusicKind::Album, q, limit).await {
                Ok(albums) => {
                    report.items = dedup_and_score_music_items(albums, q, limit);
                }
                Err(err) => report.warnings.push(musicbrainz_error_diagnostic(err)),
            }
        }
        MusicKind::Artist => {
            let mut set = JoinSet::new();
            let f_mb = Arc::clone(&fetcher);
            let q_mb = q.to_string();
            set.spawn(async move {
                search_musicbrainz(f_mb.as_ref(), MusicKind::Artist, &q_mb, limit)
                    .await
                    .map(|items| (Some(items), None))
                    .map_err(|e| ("musicbrainz", e))
            });

            let f_wd = Arc::clone(&fetcher);
            let q_wd = q.to_string();
            set.spawn(async move {
                search_wikidata_entities(f_wd.as_ref(), &q_wd, limit.min(5))
                    .await
                    .map(|ents| (None, Some(ents)))
                    .map_err(|e| ("wikidata", e))
            });

            let mut items = Vec::new();
            while let Some(joined) = set.join_next().await {
                match joined {
                    Ok(Ok((Some(mb_items), _))) => items.extend(mb_items),
                    Ok(Ok((_, Some(ents)))) => report.wikidata.extend(ents),
                    Ok(Ok(_)) => {}
                    Ok(Err(("musicbrainz", err))) => {
                        report.warnings.push(musicbrainz_error_diagnostic(err));
                    }
                    Ok(Err((src, err))) => report.warnings.push(error_to_diagnostic(src, err)),
                    Err(err) => report.warnings.push(PlatformDiagnostic::SourceError {
                        platform: "music".to_string(),
                        detail: err.to_string(),
                    }),
                }
            }
            report.items = dedup_and_score_music_items(items, q, limit);
        }
        MusicKind::Sfx => {
            let mut collected = Vec::new();
            match search_openverse_audio_filtered(
                fetcher.as_ref(),
                q,
                query.license.as_deref(),
                query.license_type.as_deref(),
                query.audio_source.as_deref(),
                MusicKind::Sfx,
                limit,
            )
            .await
            {
                Ok((items, rate_limit)) => {
                    collected.extend(items);
                    if let Some(rl) = rate_limit
                        && rl.remaining.is_some_and(|r| r <= 2)
                    {
                        report.warnings.push(PlatformDiagnostic::RateLimited {
                            platform: "openverse_audio".to_string(),
                            retry_after_secs: None,
                        });
                    }
                }
                Err(err) => report
                    .warnings
                    .push(error_to_diagnostic("openverse_audio", err)),
            }

            if let Some(api_key) = std::env::var("FREESOUND_API_KEY")
                .ok()
                .filter(|v| !v.trim().is_empty())
            {
                match search_freesound_with_key(fetcher.as_ref(), q, api_key.trim(), limit).await {
                    Ok(items) => collected.extend(items),
                    Err(err) => report.warnings.push(error_to_diagnostic("freesound", err)),
                }
            }

            let mut items = dedup_and_score_music_items(collected, q, limit);
            items.extend(build_sfx_discovery_items(q));
            report.items = items;
            report
                .attributions
                .push(BBC_REMARC_LICENSE_WARNING.to_string());
        }
    }

    report.elapsed_ms = elapsed_ms(started);
    Ok(report)
}

async fn dispatch_explicit_source(
    fetcher: Arc<dyn Fetcher>,
    query: &MusicQuery,
    source: &str,
    limit: usize,
    started: Instant,
    mut report: MusicReport,
) -> SocialResult<MusicReport> {
    let q = query.query.trim();
    match source.to_ascii_lowercase().as_str() {
        "musicbrainz" => match search_musicbrainz(fetcher.as_ref(), query.kind, q, limit).await {
            Ok(items) => report.items = dedup_and_score_music_items(items, q, limit),
            Err(err) => report.warnings.push(musicbrainz_error_diagnostic(err)),
        },
        "coverartarchive" | "coverart" => match fetch_cover_art(fetcher.as_ref(), q).await {
            Ok(cover) => report.covers.push(cover),
            Err(err) => report
                .warnings
                .push(error_to_diagnostic("coverartarchive", err)),
        },
        "listenbrainz" => {
            let res = if query.kind == MusicKind::Artist {
                fetch_listenbrainz_similar_artists(fetcher.as_ref(), q, limit).await
            } else {
                fetch_listenbrainz_popular_recordings(fetcher.as_ref(), q, limit).await
            };
            match res {
                Ok(items) => report.items = dedup_and_score_music_items(items, q, limit),
                Err(err) => report
                    .warnings
                    .push(error_to_diagnostic("listenbrainz", err)),
            }
        }
        "lrclib" => {
            match search_lyrics(fetcher.as_ref(), q, query.artist.as_deref(), limit).await {
                Ok(found) => report.lyrics = found,
                Err(err) => report.warnings.push(error_to_diagnostic("lrclib", err)),
            }
        }
        "radio_browser" | "radiobrowser" | "radio" => {
            match search_radio_stations(fetcher.as_ref(), q, limit).await {
                Ok(stations) => report.stations = stations,
                Err(err) => report
                    .warnings
                    .push(error_to_diagnostic("radio_browser", err)),
            }
        }
        "wikidata" => match search_wikidata_entities(fetcher.as_ref(), q, limit).await {
            Ok(entities) => report.wikidata = entities,
            Err(err) => report.warnings.push(error_to_diagnostic("wikidata", err)),
        },
        "openverse" | "openverse_audio" => {
            match search_openverse_audio_filtered(
                fetcher.as_ref(),
                q,
                query.license.as_deref(),
                query.license_type.as_deref(),
                query.audio_source.as_deref(),
                query.kind,
                limit,
            )
            .await
            {
                Ok((items, _rl)) => report.items = dedup_and_score_music_items(items, q, limit),
                Err(err) => report
                    .warnings
                    .push(error_to_diagnostic("openverse_audio", err)),
            }
        }
        "freesound" => match std::env::var("FREESOUND_API_KEY")
            .ok()
            .filter(|v| !v.trim().is_empty())
        {
            Some(api_key) => {
                match search_freesound_with_key(fetcher.as_ref(), q, api_key.trim(), limit).await {
                    Ok(items) => report.items = dedup_and_score_music_items(items, q, limit),
                    Err(err) => report.warnings.push(error_to_diagnostic("freesound", err)),
                }
            }
            None => report.warnings.push(PlatformDiagnostic::AuthRequired {
                platform: "freesound".to_string(),
                hint: "Set optional env var FREESOUND_API_KEY to enable direct Freesound SFX search (zero-key Openverse Audio is used by default).".to_string(),
            }),
        },
        "bbc_sfx" | "bbc" => {
            report
                .attributions
                .push(BBC_REMARC_LICENSE_WARNING.to_string());
            report.items.push(build_bbc_sfx_discovery_item(q));
        }
        "sfx_discovery" => {
            report
                .attributions
                .push(BBC_REMARC_LICENSE_WARNING.to_string());
            report.items = build_sfx_discovery_items(q);
        }
        "itunes" => {
            report
                .attributions
                .push(APPLE_ITUNES_ATTRIBUTION.to_string());
            match search_itunes_opt_in(fetcher.as_ref(), q, query.kind, limit).await {
                Ok(items) => report.items = dedup_and_score_music_items(items, q, limit),
                Err(err) => report.warnings.push(error_to_diagnostic("itunes", err)),
            }
        }
        "jamendo" => match std::env::var("JAMENDO_CLIENT_ID")
            .ok()
            .filter(|v| !v.trim().is_empty())
        {
            Some(client_id) => {
                match search_jamendo_with_key(fetcher.as_ref(), q, &client_id, limit).await {
                    Ok(items) => report.items = dedup_and_score_music_items(items, q, limit),
                    Err(err) => report.warnings.push(error_to_diagnostic("jamendo", err)),
                }
            }
            None => report.warnings.push(PlatformDiagnostic::AuthRequired {
                platform: "jamendo".to_string(),
                hint: "Set optional env var JAMENDO_CLIENT_ID to enable Jamendo search."
                    .to_string(),
            }),
        },
        "audiodb" | "theaudiodb" => match std::env::var("AUDIODB_KEY")
            .ok()
            .filter(|v| !v.trim().is_empty())
        {
            Some(api_key) => {
                match search_audiodb_with_key(fetcher.as_ref(), q, &api_key, limit).await {
                    Ok(items) => report.items = dedup_and_score_music_items(items, q, limit),
                    Err(err) => report.warnings.push(error_to_diagnostic("audiodb", err)),
                }
            }
            None => report.warnings.push(PlatformDiagnostic::AuthRequired {
                platform: "audiodb".to_string(),
                hint: "Set optional env var AUDIODB_KEY to enable TheAudioDB search.".to_string(),
            }),
        },
        other => {
            return Err(SocialError::InvalidInput(format!(
                "unknown music source '{other}'"
            )));
        }
    }
    report.elapsed_ms = elapsed_ms(started);
    Ok(report)
}

fn musicbrainz_error_diagnostic(err: SocialError) -> PlatformDiagnostic {
    match err {
        SocialError::Fetch(bs_core::BeastError::HttpStatus(503))
        | SocialError::Fetch(bs_core::BeastError::Blocked {
            status: Some(503), ..
        }) => PlatformDiagnostic::SourceError {
            platform: "musicbrainz".to_string(),
            detail: "MusicBrainz returned HTTP 503 (temporarily unavailable or rate-limited); retry shortly or try --source openverse_audio / --source itunes".to_string(),
        },
        other => error_to_diagnostic("musicbrainz", other),
    }
}

fn non_empty_str(obj: &Value, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    const SAMPLE_MBID: &str = "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d";

    #[test]
    fn lucene_escaping_handles_special_chars_and_boolean_ops() {
        let escaped = escape_musicbrainz_query(r#"AC/DC (Live) && "Back: Black" || 1+1!"#);
        assert_eq!(
            escaped,
            r#"AC\/DC \(Live\) \&& \"Back\: Black\" \|| 1\+1\!"#
        );
    }

    #[test]
    fn excluded_sources_block_deezer_and_fma() {
        assert!(is_excluded_source("deezer"));
        assert!(is_excluded_source("DEEZER"));
        assert!(is_excluded_source("fma"));
        assert!(is_excluded_source("freemusicarchive"));
        assert!(!is_excluded_source("musicbrainz"));
        assert!(!is_excluded_source("itunes"));
    }

    #[test]
    fn mbid_validation_accepts_uuid_only() {
        assert!(is_valid_mbid(SAMPLE_MBID));
        assert!(is_valid_mbid(&SAMPLE_MBID.to_ascii_uppercase()));
        assert!(!is_valid_mbid("not-a-uuid"));
        assert!(!is_valid_mbid(""));
    }

    #[test]
    fn parse_lrc_lyrics_handles_metadata_multi_tags_and_sorting() {
        let raw = "\
[ti:Example]
[ar:Demo Artist]
[00:12.50]Second line
[00:05.5][00:25.123]Chorus line
[00:02]Intro
[01:00.00]One minute
";
        let lines = parse_lrc_lyrics(raw);
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0].timestamp_ms, 2_000);
        assert_eq!(lines[0].text, "Intro");
        assert_eq!(lines[1].timestamp_ms, 5_500);
        assert_eq!(lines[1].text, "Chorus line");
        assert_eq!(lines[2].timestamp_ms, 12_500);
        assert_eq!(lines[2].text, "Second line");
        assert_eq!(lines[3].timestamp_ms, 25_123);
        assert_eq!(lines[3].text, "Chorus line");
        assert_eq!(lines[4].timestamp_ms, 60_000);
        assert_eq!(lines[4].text, "One minute");
    }

    #[test]
    fn musicbrainz_parser_extracts_recording_fields() {
        let json: Value = serde_json::json!({
            "recordings": [{
                "id": SAMPLE_MBID,
                "title": "Blue in Green",
                "length": 327000,
                "score": 98,
                "first-release-date": "1959-08-17",
                "isrcs": ["ussm15900112"],
                "artist-credit": [
                    {"name": "Miles Davis", "joinphrase": " & "},
                    {"name": "Bill Evans", "joinphrase": ""}
                ],
                "releases": [{"title": "Kind of Blue"}],
                "tags": [{"name": "jazz"}, {"name": "modal"}]
            }]
        });
        let items = parse_musicbrainz_response(&json, MusicKind::Track, 5);
        assert_eq!(items.len(), 1);
        let item = &items[0];
        assert_eq!(item.title, "Blue in Green");
        assert_eq!(item.artist.as_deref(), Some("Miles Davis & Bill Evans"));
        assert_eq!(item.album.as_deref(), Some("Kind of Blue"));
        assert_eq!(item.isrc.as_deref(), Some("USSM15900112"));
        assert_eq!(item.duration_ms, Some(327_000));
        assert_eq!(item.tags, vec!["jazz", "modal"]);
    }

    #[test]
    fn cover_art_parser_extracts_front_back_and_thumbnails() {
        let json: Value = serde_json::json!({
            "release": format!("https://musicbrainz.org/release/{SAMPLE_MBID}"),
            "images": [
                {
                    "id": 123,
                    "front": true,
                    "back": false,
                    "types": ["Front"],
                    "image": "https://coverartarchive.org/front.jpg",
                    "thumbnails": {
                        "small": "https://coverartarchive.org/small.jpg",
                        "large": "https://coverartarchive.org/large.jpg",
                        "250": "https://coverartarchive.org/250.jpg",
                        "500": "https://coverartarchive.org/500.jpg",
                        "1200": "https://coverartarchive.org/1200.jpg"
                    }
                },
                {
                    "id": "456",
                    "front": false,
                    "back": true,
                    "types": ["Back"],
                    "image": "https://coverartarchive.org/back.jpg",
                    "thumbnails": {}
                }
            ]
        });
        let cover = parse_cover_art_response(SAMPLE_MBID, &json);
        assert_eq!(
            cover.front_url.as_deref(),
            Some("https://coverartarchive.org/front.jpg")
        );
        assert_eq!(
            cover.back_url.as_deref(),
            Some("https://coverartarchive.org/back.jpg")
        );
        assert_eq!(cover.images.len(), 2);
        assert_eq!(
            cover.images[0].thumbnails.px_500.as_deref(),
            Some("https://coverartarchive.org/500.jpg")
        );
    }

    #[test]
    fn dedup_and_score_merges_by_mbid_and_isrc_preserving_audio_url() {
        let a = MusicItem {
            title: "Midnight City".to_string(),
            artist: Some("Demo".to_string()),
            album: None,
            kind: MusicKind::Track,
            mbid: Some(SAMPLE_MBID.to_string()),
            isrc: Some("FR1234567890".to_string()),
            release_date: None,
            duration_ms: None,
            source: "musicbrainz".to_string(),
            url: "https://musicbrainz.org/recording/x".to_string(),
            audio_url: None,
            license: Some("CC0 1.0".to_string()),
            license_url: None,
            attribution: None,
            tags: Vec::new(),
            disambiguation: None,
            score: 85.0,
        };
        let b = MusicItem {
            mbid: None,
            audio_url: Some("https://cdn.example.org/midnight.ogg".to_string()),
            source: "openverse".to_string(),
            score: 60.0,
            ..a.clone()
        };
        let out = dedup_and_score_music_items(vec![a, b], "midnight city", 10);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].source, "musicbrainz");
        assert_eq!(
            out[0].audio_url.as_deref(),
            Some("https://cdn.example.org/midnight.ogg")
        );
    }

    #[test]
    fn shuffled_radio_mirrors_preserves_all_entries() {
        let shuffled = shuffled_radio_mirrors();
        assert_eq!(shuffled.len(), RADIO_BROWSER_MIRRORS.len());
        for m in RADIO_BROWSER_MIRRORS {
            assert!(shuffled.contains(m));
        }
    }

    #[test]
    fn wikidata_search_and_entity_parsers_extract_mbid() {
        let search_json = serde_json::json!({
            "search": [{
                "id": "Q254",
                "label": "Ludwig van Beethoven",
                "description": "German composer",
                "concepturi": "http://www.wikidata.org/entity/Q254"
            }]
        });
        let list = parse_wikidata_search(&search_json, 5);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "Q254");
        assert_eq!(list[0].license, "CC0 1.0");

        let entity_json = serde_json::json!({
            "entities": {
                "Q254": {
                    "labels": {"en": {"value": "Ludwig van Beethoven"}},
                    "descriptions": {"en": {"value": "German composer"}},
                    "claims": {
                        "P434": [{"mainsnak": {"datavalue": {"value": SAMPLE_MBID}}}]
                    }
                }
            }
        });
        let ent = parse_wikidata_entity("q254", &entity_json).expect("entity");
        assert_eq!(ent.mbid.as_deref(), Some(SAMPLE_MBID));
    }

    #[test]
    fn openverse_audio_url_includes_cc_license_filter() {
        let url = build_openverse_audio_url("ambient synth", Some("CC0"), 12);
        assert!(url.starts_with("https://api.openverse.org/v1/audio/?q="));
        assert!(url.contains("license=cc0"));
        assert!(url.contains("page_size=12"));
    }

    #[test]
    fn optional_music_env_vars_are_never_required() {
        let specs = optional_music_env_vars();
        assert_eq!(specs.len(), 3);
        assert!(specs.iter().all(|s| !s.required));
        assert!(specs.iter().any(|s| s.env_var == "JAMENDO_CLIENT_ID"));
        assert!(specs.iter().any(|s| s.env_var == "AUDIODB_KEY"));
        assert!(specs.iter().any(|s| s.env_var == "FREESOUND_API_KEY"));
    }

    #[test]
    fn music_kind_parses_sfx_aliases() {
        assert_eq!("sfx".parse::<MusicKind>().expect("sfx"), MusicKind::Sfx);
        assert_eq!("sound".parse::<MusicKind>().expect("sound"), MusicKind::Sfx);
        assert_eq!(
            "ambient".parse::<MusicKind>().expect("ambient"),
            MusicKind::Sfx
        );
        assert_eq!(MusicKind::Sfx.as_str(), "sfx");
        assert_eq!(MusicKind::Sfx.musicbrainz_entity(), "recording");
    }

    #[test]
    fn openverse_audio_filtered_url_and_ratelimit_header_parsing() {
        let url = build_openverse_audio_url_filtered(
            "rain thunder",
            Some("cc0"),
            Some("commercial"),
            Some("freesound,wikimedia_audio,unknown"),
            15,
        );
        assert!(url.contains("license=cc0"));
        assert!(url.contains("license_type=commercial"));
        assert!(url.contains("source=freesound%2Cwikimedia%5Faudio"));
        assert!(!url.contains("unknown"));
        assert!(url.contains("page_size=15"));

        let headers = vec![
            ("X-RateLimit-Limit".to_string(), "20/minute".to_string()),
            ("x-ratelimit-remaining".to_string(), "17".to_string()),
        ];
        let rl = parse_openverse_rate_limit(&headers).expect("rate limit");
        assert_eq!(rl.limit, Some(20));
        assert_eq!(rl.remaining, Some(17));
        assert_eq!(rl.raw_header.as_deref(), Some("20/minute"));
    }

    #[test]
    fn sfx_discovery_items_include_bbc_remarc_warning_and_royalty_free_links() {
        let items = build_sfx_discovery_items("rain");
        assert_eq!(items.len(), 4);
        let bbc = items.iter().find(|i| i.source == "bbc_sfx").expect("bbc");
        assert!(
            bbc.attribution
                .as_deref()
                .is_some_and(|a| a.contains("RemArc") && a.contains("NOT cleared for commercial"))
        );
        assert!(
            items
                .iter()
                .any(|i| i.source == "mixkit" && i.tags.iter().any(|t| t == "attribution-free"))
        );
        assert!(
            items.iter().any(
                |i| i.source == "pixabay_sfx" && i.tags.iter().any(|t| t == "attribution-free")
            )
        );
        assert!(items.iter().any(|i| {
            i.source == "open_audio_search" && i.tags.iter().any(|t| t == "transcript-indexed")
        }));
    }

    #[tokio::test]
    async fn search_music_sfx_queries_openverse_and_surfaces_discovery_links() {
        let mock = Arc::new(MockFetcher::new().with_json(
            "api.openverse.org/v1/audio/",
            r#"{"results":[{"title":"Thunder Clap","creator":"FieldRec","foreign_landing_url":"https://openverse.org/audio/9","url":"https://cdn.example.org/thunder.wav","license":"cc0","source":"freesound","duration":4200}]}"#,
        ));
        let mut q = MusicQuery::new("thunder").with_kind(MusicKind::Sfx);
        q.license = Some("cc0".to_string());
        q.license_type = Some("commercial".to_string());
        q.audio_source = Some("freesound".to_string());
        let report = search_music(Arc::clone(&mock) as Arc<dyn Fetcher>, q)
            .await
            .expect("sfx search");
        assert!(report.items.iter().any(|i| {
            i.source == "openverse" && i.kind == MusicKind::Sfx && i.title == "Thunder Clap"
        }));
        assert!(report.items.iter().any(|i| i.source == "bbc_sfx"));
        assert!(
            report
                .attributions
                .iter()
                .any(|a| a == BBC_REMARC_LICENSE_WARNING)
        );
        let reqs = mock.recorded_requests();
        assert!(reqs.iter().any(|r| {
            r.url.contains("api.openverse.org/v1/audio/")
                && r.url.contains("license=cc0")
                && r.url.contains("license_type=commercial")
                && r.url.contains("source=freesound")
        }));
    }

    #[tokio::test]
    async fn rate_limiter_enforces_minimum_spacing() {
        let limiter = MusicBrainzRateLimiter::new(Duration::from_millis(30));
        limiter.acquire().await;
        let t0 = Instant::now();
        limiter.acquire().await;
        assert!(t0.elapsed() >= Duration::from_millis(20));
    }

    #[tokio::test]
    async fn search_music_rejects_excluded_sources() {
        let mock = Arc::new(MockFetcher::new());
        let err = search_music(
            Arc::clone(&mock) as Arc<dyn Fetcher>,
            MusicQuery::new("test").with_source("deezer"),
        )
        .await
        .expect_err("deezer must be rejected");
        assert!(err.to_string().contains("2027"));

        let err_fma = search_music(mock, MusicQuery::new("test").with_source("fma"))
            .await
            .expect_err("fma must be rejected");
        assert!(err_fma.to_string().contains("FMA"));
    }

    #[tokio::test]
    async fn search_music_itunes_is_opt_in_with_attribution() {
        let mock = Arc::new(MockFetcher::new().with_json(
            "itunes.apple.com",
            r#"{"results":[{"trackName":"Demo Song","artistName":"Demo Artist","collectionName":"Demo Album","trackViewUrl":"https://music.apple.com/track/1","previewUrl":"https://audio.example.org/p.m4a","trackTimeMillis":180000,"primaryGenreName":"Electronic"}]}"#,
        ));
        let report = search_music(
            Arc::clone(&mock) as Arc<dyn Fetcher>,
            MusicQuery::new("demo")
                .with_kind(MusicKind::Track)
                .with_source("itunes"),
        )
        .await
        .expect("opt-in itunes");
        assert_eq!(report.items.len(), 1);
        assert_eq!(report.attributions, vec![APPLE_ITUNES_ATTRIBUTION]);
        assert_eq!(report.items[0].source, "itunes");
        mock.assert_no_fallbacks();
    }

    #[tokio::test]
    async fn search_music_track_fans_out_without_itunes() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "musicbrainz.org",
                    &format!(
                        r#"{{"recordings":[{{"id":"{SAMPLE_MBID}","title":"Open Signal","score":90,"artist-credit":[{{"name":"CC Artist","joinphrase":""}}]}}]}}"#
                    ),
                )
                .with_json(
                    "api.openverse.org",
                    r#"{"results":[{"title":"Open Signal","creator":"CC Artist","foreign_landing_url":"https://openverse.org/audio/1","url":"https://cdn.example.org/open.mp3","license":"cc0","duration":123000}]}"#,
                ),
        );
        let report = search_music(
            Arc::clone(&mock) as Arc<dyn Fetcher>,
            MusicQuery::new("open signal"),
        )
        .await
        .expect("track search");
        assert_eq!(report.items.len(), 1);
        assert_eq!(
            report.items[0].audio_url.as_deref(),
            Some("https://cdn.example.org/open.mp3")
        );
        let reqs = mock.recorded_requests();
        assert!(reqs.iter().all(|r| !r.url.contains("itunes.apple.com")));
        assert!(reqs.iter().all(|r| !r.url.contains("deezer")));
        assert!(reqs.iter().all(|r| !r.url.contains("freemusicarchive")));
        assert!(reqs.iter().all(|r| {
            r.headers
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case("user-agent") && v == MUSIC_USER_AGENT)
        }));
    }

    #[tokio::test]
    async fn search_music_lyrics_and_radio_work_zero_key() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "lrclib.net/api/get",
                    r#"{"id":42,"trackName":"Horizon","artistName":"Synth","duration":200.0,"instrumental":false,"plainLyrics":"Line one","syncedLyrics":"[00:01.00]Line one\n[00:05.50]Line two"}"#,
                )
                .with_json(
                    "radio-browser.info",
                    r#"[{"stationuuid":"st-1","name":"Open Jazz FM","url":"https://stream.example.org/jazz.mp3","url_resolved":"https://stream.example.org/jazz-live.mp3","country":"DE","countrycode":"DE","tags":"jazz,ambient","codec":"MP3","bitrate":128,"votes":500,"hls":0}]"#,
                ),
        );
        let mut lq = MusicQuery::new("Horizon").with_kind(MusicKind::Lyrics);
        lq.artist = Some("Synth".to_string());
        let lyr_report = search_music(Arc::clone(&mock) as Arc<dyn Fetcher>, lq)
            .await
            .expect("lyrics search");
        assert_eq!(lyr_report.lyrics.len(), 1);
        assert_eq!(lyr_report.lyrics[0].lines.len(), 2);
        assert_eq!(lyr_report.lyrics[0].lines[1].timestamp_ms, 5_500);

        let radio_report = search_music(mock, MusicQuery::new("jazz").with_kind(MusicKind::Radio))
            .await
            .expect("radio search");
        assert_eq!(radio_report.stations.len(), 1);
        assert_eq!(radio_report.stations[0].name, "Open Jazz FM");
        assert_eq!(
            radio_report.stations[0].url_resolved.as_deref(),
            Some("https://stream.example.org/jazz-live.mp3")
        );
    }

    #[tokio::test]
    async fn listenbrainz_popular_and_similar_parsers_work() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "popularity/top-recordings-for-artist",
                    &format!(
                        r#"[{{"recording_mbid":"{SAMPLE_MBID}","recording_name":"Top Track","artist_name":"Band","release_name":"LP","total_listen_count":50000}}]"#
                    ),
                )
                .with_json(
                    "similarity/artists",
                    &format!(
                        r#"[{{"artist_mbid":"{SAMPLE_MBID}","name":"Related Band","score":0.87,"comment":"indie"}}]"#
                    ),
                ),
        );
        let top = fetch_listenbrainz_popular_recordings(mock.as_ref(), SAMPLE_MBID, 5)
            .await
            .expect("top recordings");
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].title, "Top Track");

        let sim = fetch_listenbrainz_similar_artists(mock.as_ref(), SAMPLE_MBID, 5)
            .await
            .expect("similar artists");
        assert_eq!(sim.len(), 1);
        assert_eq!(sim[0].title, "Related Band");
        assert!((sim[0].score - 87.0).abs() < 0.01);
    }

    #[tokio::test]
    async fn musicbrainz_503_and_openverse_key_normalized_and_bbc_sfx_labeled() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_status("musicbrainz.org", 503, "text/plain", "Service Unavailable")
                .with_status("api.openverse.org", 500, "text/plain", "boom"),
        );
        let report = search_music(mock, MusicQuery::new("ambient"))
            .await
            .expect("graceful partial failure");
        assert!(report.items.is_empty());
        assert!(report.warnings.iter().any(|w| matches!(
            w,
            PlatformDiagnostic::SourceError { platform, detail }
                if platform == "musicbrainz" && detail.contains("503") && detail.contains("openverse_audio")
        )));
        assert!(report.warnings.iter().any(|w| matches!(
            w,
            PlatformDiagnostic::SourceError { platform, .. }
                if platform == "openverse_audio"
        )));

        let bbc = build_bbc_sfx_discovery_item("rain");
        assert!(bbc.title.contains("search link"));
        assert!(bbc.tags.iter().any(|t| t == "search-link"));
        assert!(
            bbc.disambiguation
                .as_deref()
                .is_some_and(|d| d.contains("Search URL"))
        );
    }

    #[test]
    fn normalize_isrc_validates_12_char_standard_format() {
        assert_eq!(
            normalize_isrc("fr-12a-24-00042").as_deref(),
            Some("FR12A2400042")
        );
        assert_eq!(
            normalize_isrc("USRC17607839").as_deref(),
            Some("USRC17607839")
        );
        assert_eq!(normalize_isrc("12-123-24-00042"), None);
        assert_eq!(normalize_isrc("USRC1760783X"), None);
        assert_eq!(normalize_isrc("TOO-SHORT"), None);
    }
}
