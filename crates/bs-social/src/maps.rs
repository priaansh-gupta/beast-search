#![forbid(unsafe_code)]
//! Geographic & POI search (`bs maps`): OpenStreetMap Nominatim/Overpass `--osm` default + Google Maps fallback.

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::{Fetcher, HttpMethod};
use bs_extract::Document;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::types::{
    AuthFallbackConfig, PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse,
};
use crate::util::{api_get, elapsed_ms, encode_param, fetch_json, public_html_get};

/// Map backend selection (`--osm` is the default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MapBackend {
    /// OpenStreetMap Nominatim + Overpass (default, zero-auth).
    #[default]
    Osm,
    /// Google Maps public web fallback (requires CDP/cookies on consent/JS walls).
    GoogleMaps,
}

/// Query parameters for `bs maps`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapsQuery {
    /// Place name, address, or Overpass amenity keyword.
    pub query: String,
    /// Map provider (`Osm` by default).
    #[serde(default)]
    pub backend: MapBackend,
    /// Optional Overpass QL query (e.g. `[out:json];node["amenity"="cafe"](around:500,37.77,-122.41);out;`).
    pub overpass_ql: Option<String>,
    /// Maximum results to return.
    #[serde(default = "default_limit")]
    pub limit: usize,
    /// Optional auth/CDP config for Google Maps fallback.
    #[serde(default)]
    pub auth: AuthFallbackConfig,
}

const fn default_limit() -> usize {
    10
}

impl MapsQuery {
    /// Creates an `--osm` default maps query.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            backend: MapBackend::Osm,
            overpass_ql: None,
            limit: 10,
            auth: AuthFallbackConfig::default(),
        }
    }
}

/// Normalized geographic location or POI result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapPlace {
    /// Place display name.
    pub name: String,
    /// Latitude in decimal degrees.
    pub lat: Option<f64>,
    /// Longitude in decimal degrees.
    pub lon: Option<f64>,
    /// Category or OSM class/type (e.g. `"amenity:cafe"`).
    pub category: Option<String>,
    /// Formatted address or display label.
    pub address: Option<String>,
    /// Originating provider (`"osm_nominatim"`, `"osm_overpass"`, `"google_maps"`).
    pub source: String,
    /// Map link URL.
    pub url: String,
}

/// Searches OpenStreetMap Nominatim/Overpass (`--osm` default) or Google Maps fallback.
pub async fn search_maps(
    fetcher: Arc<dyn Fetcher>,
    query: MapsQuery,
) -> SocialResult<SocialSearchResponse<MapPlace>> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() && query.overpass_ql.as_deref().unwrap_or("").trim().is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let limit = query.limit.clamp(1, 50);

    let mut warnings = Vec::new();
    let items = match query.backend {
        MapBackend::Osm => {
            if let Some(ref ql) = query.overpass_ql {
                query_overpass(&*fetcher, ql, limit).await?
            } else {
                query_nominatim(&*fetcher, trimmed, limit).await?
            }
        }
        MapBackend::GoogleMaps => {
            match query_google_maps_fallback(&*fetcher, trimmed, &query.auth).await {
                Ok((places, diag)) => {
                    if let Some(d) = diag {
                        warnings.push(d);
                    }
                    places
                }
                Err(err) => {
                    warnings.push(crate::util::error_to_diagnostic("google_maps", err));
                    Vec::new()
                }
            }
        }
    };

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

async fn query_nominatim(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<MapPlace>> {
    let url = format!(
        "https://nominatim.openstreetmap.org/search?q={}&format=jsonv2&addressdetails=1&limit={limit}",
        encode_param(q)
    );
    let rows: Vec<Value> = fetch_json(fetcher, api_get(url), "osm_nominatim").await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let name = r
                .get("name")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .or_else(|| r.get("display_name").and_then(Value::as_str))?
                .to_string();
            let lat = r
                .get("lat")
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<f64>().ok());
            let lon = r
                .get("lon")
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<f64>().ok());
            let class = r.get("class").and_then(Value::as_str);
            let kind = r.get("type").and_then(Value::as_str);
            let category = match (class, kind) {
                (Some(c), Some(k)) => Some(format!("{c}:{k}")),
                _ => None,
            };
            let osm_type = r.get("osm_type").and_then(Value::as_str).unwrap_or("node");
            let osm_id = r.get("osm_id").and_then(Value::as_u64).unwrap_or(0);
            Some(MapPlace {
                name,
                lat,
                lon,
                category,
                address: r
                    .get("display_name")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                source: "osm_nominatim".to_string(),
                url: format!("https://www.openstreetmap.org/{osm_type}/{osm_id}"),
            })
        })
        .collect())
}

async fn query_overpass(
    fetcher: &dyn Fetcher,
    overpass_ql: &str,
    limit: usize,
) -> SocialResult<Vec<MapPlace>> {
    let mut req = api_get("https://overpass-api.de/api/interpreter");
    req.method = HttpMethod::Post;
    req.content_type = Some("application/x-www-form-urlencoded".to_string());
    req.body = Some(format!("data={}", encode_param(overpass_ql)).into_bytes());

    let data: Value = fetch_json(fetcher, req, "osm_overpass").await?;
    let elements = data
        .get("elements")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(elements
        .into_iter()
        .take(limit)
        .map(|el| {
            let id = el.get("id").and_then(Value::as_u64).unwrap_or(0);
            let osm_type = el.get("type").and_then(Value::as_str).unwrap_or("node");
            let lat = el
                .get("lat")
                .and_then(Value::as_f64)
                .or_else(|| el.pointer("/center/lat").and_then(Value::as_f64));
            let lon = el
                .get("lon")
                .and_then(Value::as_f64)
                .or_else(|| el.pointer("/center/lon").and_then(Value::as_f64));
            let tags = el.get("tags");
            let name = tags
                .and_then(|t| t.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("Unnamed POI")
                .to_string();
            let category = tags
                .and_then(|t| t.get("amenity").or_else(|| t.get("shop")))
                .and_then(Value::as_str)
                .map(str::to_string);
            MapPlace {
                name,
                lat,
                lon,
                category,
                address: tags
                    .and_then(|t| t.get("addr:street"))
                    .and_then(Value::as_str)
                    .map(str::to_string),
                source: "osm_overpass".to_string(),
                url: format!("https://www.openstreetmap.org/{osm_type}/{id}"),
            }
        })
        .collect())
}

async fn query_google_maps_fallback(
    fetcher: &dyn Fetcher,
    q: &str,
    auth: &AuthFallbackConfig,
) -> SocialResult<(Vec<MapPlace>, Option<PlatformDiagnostic>)> {
    let url = format!("https://www.google.com/maps/search/{}", encode_param(q));
    let mut req = public_html_get(&url);
    req.cookies = auth.cookies.clone();
    let resp = fetcher.fetch(req).await?;
    crate::util::check_status(&resp, "google_maps")?;

    let body = String::from_utf8_lossy(&resp.body);
    let lower = body.to_ascii_lowercase();
    if lower.contains("consent.google.com") || lower.contains("accounts.google.com") {
        return Ok((
            Vec::new(),
            Some(PlatformDiagnostic::AuthRequired {
                platform: "google_maps".to_string(),
                hint: "Google Maps consent/login wall detected; pass cookies or use --cdp, or default --osm".to_string(),
            }),
        ));
    }

    let doc = Document::parse(&resp.body, &url, resp.charset.as_deref());
    let title = doc.title();
    if lower.contains("enablejs") || title.is_empty() {
        let hint = match auth.cdp_endpoint {
            Some(ref ep) => format!("Google Maps requires JS rendering via CDP endpoint {ep}"),
            None => {
                "Google Maps requires a live browser/CDP session; pass --cdp or use --osm default"
                    .to_string()
            }
        };
        return Ok((
            Vec::new(),
            Some(PlatformDiagnostic::CdpRequired {
                platform: "google_maps".to_string(),
                hint,
            }),
        ));
    }

    Ok((
        vec![MapPlace {
            name: title,
            lat: None,
            lon: None,
            category: None,
            address: None,
            source: "google_maps".to_string(),
            url,
        }],
        None,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn maps_defaults_to_osm_nominatim_and_supports_overpass() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "nominatim.openstreetmap.org",
                    r#"[{"osm_type":"node","osm_id":123,"name":"Blue Bottle","display_name":"Blue Bottle, SF","lat":"37.77","lon":"-122.41","class":"amenity","type":"cafe"}]"#,
                )
                .with_json(
                    "overpass-api.de",
                    r#"{"elements":[{"type":"node","id":456,"lat":37.78,"lon":-122.42,"tags":{"name":"Sightglass","amenity":"cafe","addr:street":"7th St"}}]}"#,
                ),
        );

        let res = search_maps(mock.clone(), MapsQuery::new("Blue Bottle SF"))
            .await
            .expect("nominatim");
        assert_eq!(res.items[0].source, "osm_nominatim");
        assert_eq!(res.items[0].category.as_deref(), Some("amenity:cafe"));

        let mut oq = MapsQuery::new("cafe");
        oq.overpass_ql = Some("[out:json];node[amenity=cafe];out;".to_string());
        let ores = search_maps(mock.clone(), oq).await.expect("overpass");
        mock.assert_no_fallbacks();
        assert_eq!(ores.items[0].source, "osm_overpass");
        assert_eq!(ores.items[0].name, "Sightglass");
    }

    #[tokio::test]
    async fn google_maps_fallback_emits_explicit_cdp_or_auth_diagnostics() {
        let mock = Arc::new(MockFetcher::new().with_html(
            "google.com/maps",
            "<html><body>Please enablejs to view Google Maps</body></html>",
        ));
        let mut q = MapsQuery::new("coffee");
        q.backend = MapBackend::GoogleMaps;
        let res = search_maps(mock.clone(), q).await.expect("gmaps");
        mock.assert_no_fallbacks();
        assert!(res.items.is_empty());
        assert!(matches!(
            res.warnings.first(),
            Some(PlatformDiagnostic::CdpRequired { platform, .. }) if platform == "google_maps"
        ));
    }
}
