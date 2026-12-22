#![forbid(unsafe_code)]
//! YouTube zero-API-key `ytInitialData` search, channel RSS watcher, trend velocity, and `--transcript` quotes.

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::types::{SocialError, SocialResult, SocialSearchResponse};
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
    collect_video_renderers(&json, &mut videos, limit.max(1));

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items: videos,
        warnings: Vec::new(),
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
    let url = format!(
        "https://www.youtube.com/feeds/videos.xml?channel_id={}",
        encode_param(clean_id)
    );
    let xml = fetch_text(&*fetcher, api_get(url), "youtube_rss").await?;
    let entries = parse_feed_entries(&xml, "youtube_rss");
    Ok(entries
        .into_iter()
        .take(limit.max(1))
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptionTrack {
    /// BCP-47 language code (e.g. `"en"`, `"en-US"`, `"es"`, `"ja"`).
    pub language_code: String,
    /// Human-readable track name if present.
    pub name: Option<String>,
    /// `true` when the track is auto-generated speech recognition (`kind == "asr"`).
    pub is_asr: bool,
    /// Direct timedtext XML endpoint URL.
    pub base_url: String,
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
    let xml = fetch_text(&*fetcher, api_get(&chosen.base_url), "youtube_captions").await?;
    let segments = parse_timedtext_xml(&xml);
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
    if let Some(idx) = s.find("youtu.be/") {
        let rest = &s[idx + 9..];
        let id: String = rest.chars().take_while(|&c| c != '?' && c != '/').collect();
        if !id.is_empty() {
            return Some(id);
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
}
