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
    /// Optional city context for bare amenity keywords or presets.
    #[serde(default)]
    pub city: Option<String>,
    /// Optional latitude for coordinate-scoped POI searches.
    #[serde(default)]
    pub lat: Option<f64>,
    /// Optional longitude for coordinate-scoped POI searches.
    #[serde(default)]
    pub lon: Option<f64>,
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
            city: None,
            lat: None,
            lon: None,
            auth: AuthFallbackConfig::default(),
        }
    }
}

/// Built-in OpenStreetMap Overpass POI presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MapPreset {
    /// Event venues (conference centres, halls, theatres, convention venues).
    EventsVenues,
    /// Event vendors (caterers, florists, photographers, rental services, AV).
    EventsVendors,
    /// Public transit stops, stations, and terminals.
    Transit,
}

impl MapPreset {
    /// Parses a preset slug (`"events-venues"`, `"events-vendors"`, `"transit"`).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "events-venues" | "events_venues" => Some(Self::EventsVenues),
            "events-vendors" | "events_vendors" => Some(Self::EventsVendors),
            "transit" => Some(Self::Transit),
            _ => None,
        }
    }

    /// Canonical kebab-case preset name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EventsVenues => "events-venues",
            Self::EventsVendors => "events-vendors",
            Self::Transit => "transit",
        }
    }
}

/// Builds an Overpass QL query around `(lat, lon)` within `radius_m` meters for a [`MapPreset`].
#[must_use]
pub fn build_preset_overpass_ql(preset: MapPreset, lat: f64, lon: f64, radius_m: u32) -> String {
    let r = radius_m.clamp(50, 50_000);
    let body = match preset {
        MapPreset::EventsVenues => format!(
            "nwr[\"amenity\"~\"^(events_venue|conference_centre|community_centre|theatre|arts_centre|cinema)$\"](around:{r},{lat:.6},{lon:.6});\
             nwr[\"tourism\"~\"^(hotel|gallery|museum)$\"][\"conference\"](around:{r},{lat:.6},{lon:.6});"
        ),
        MapPreset::EventsVendors => format!(
            "nwr[\"craft\"~\"^(caterer|photographer|florist|signmaker|printer)$\"](around:{r},{lat:.6},{lon:.6});\
             nwr[\"shop\"~\"^(florist|party|rental|music|photo)$\"](around:{r},{lat:.6},{lon:.6});\
             nwr[\"amenity\"=\"events_centre\"](around:{r},{lat:.6},{lon:.6});"
        ),
        MapPreset::Transit => format!(
            "nwr[\"public_transport\"~\"^(station|stop_position|platform)$\"](around:{r},{lat:.6},{lon:.6});\
             nwr[\"railway\"~\"^(station|halt|tram_stop|subway_entrance)$\"](around:{r},{lat:.6},{lon:.6});\
             node[\"highway\"=\"bus_stop\"](around:{r},{lat:.6},{lon:.6});\
             nwr[\"amenity\"~\"^(bus_station|ferry_terminal)$\"](around:{r},{lat:.6},{lon:.6});"
        ),
    };
    format!("[out:json][timeout:25];({body});out center tags;")
}

/// Builds a [`MapsQuery`] preconfigured for a [`MapPreset`] around `(lat, lon)`.
#[must_use]
pub fn maps_query_for_preset(
    preset: MapPreset,
    lat: f64,
    lon: f64,
    radius_m: u32,
    limit: usize,
) -> MapsQuery {
    MapsQuery {
        query: preset.as_str().to_string(),
        backend: MapBackend::Osm,
        overpass_ql: Some(build_preset_overpass_ql(preset, lat, lon, radius_m)),
        limit: limit.clamp(1, 50),
        city: None,
        lat: Some(lat),
        lon: Some(lon),
        auth: AuthFallbackConfig::default(),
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
    /// Public website URL from OSM `website` / `contact:website` tag if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
    /// Public phone number from OSM `phone` / `contact:phone` tag if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    /// Originating provider (`"osm_nominatim"`, `"osm_overpass"`, `"google_maps"`).
    pub source: String,
    /// Map link URL.
    pub url: String,
}

/// Filters `places` to those missing a public website (for `--missing-website` lead filtering).
#[must_use]
pub fn filter_missing_website(places: Vec<MapPlace>) -> Vec<MapPlace> {
    places
        .into_iter()
        .filter(|place| {
            place
                .website
                .as_deref()
                .map(str::trim)
                .is_none_or(str::is_empty)
        })
        .collect()
}

/// Common natural-language category prefixes mapped to Overpass QL tag filters.
const AMENITY_PREFIXES: &[(&str, &str)] = &[
    ("coffee shops", r#"["amenity"="cafe"]"#),
    ("coffee shop", r#"["amenity"="cafe"]"#),
    ("coffee", r#"["amenity"="cafe"]"#),
    ("cafes", r#"["amenity"="cafe"]"#),
    ("cafe", r#"["amenity"="cafe"]"#),
    ("cafés", r#"["amenity"="cafe"]"#),
    ("café", r#"["amenity"="cafe"]"#),
    (
        "pizza places",
        r#"["amenity"~"^(restaurant|fast_food)$"]["cuisine"~"pizza",i]"#,
    ),
    (
        "pizza shops",
        r#"["amenity"~"^(restaurant|fast_food)$"]["cuisine"~"pizza",i]"#,
    ),
    (
        "pizzerias",
        r#"["amenity"~"^(restaurant|fast_food)$"]["cuisine"~"pizza",i]"#,
    ),
    (
        "pizzeria",
        r#"["amenity"~"^(restaurant|fast_food)$"]["cuisine"~"pizza",i]"#,
    ),
    (
        "pizza",
        r#"["amenity"~"^(restaurant|fast_food)$"]["cuisine"~"pizza",i]"#,
    ),
    ("restaurants", r#"["amenity"="restaurant"]"#),
    ("restaurant", r#"["amenity"="restaurant"]"#),
    ("bars", r#"["amenity"~"^(bar|pub)$"]"#),
    ("bar", r#"["amenity"~"^(bar|pub)$"]"#),
    ("pubs", r#"["amenity"~"^(bar|pub)$"]"#),
    ("pub", r#"["amenity"~"^(bar|pub)$"]"#),
    ("bakeries", r#"["shop"="bakery"]"#),
    ("bakery", r#"["shop"="bakery"]"#),
    ("bookstores", r#"["shop"="books"]"#),
    ("bookstore", r#"["shop"="books"]"#),
    ("book shops", r#"["shop"="books"]"#),
    ("book shop", r#"["shop"="books"]"#),
    ("pharmacies", r#"["amenity"="pharmacy"]"#),
    ("pharmacy", r#"["amenity"="pharmacy"]"#),
    ("hospitals", r#"["amenity"="hospital"]"#),
    ("hospital", r#"["amenity"="hospital"]"#),
    ("clinics", r#"["amenity"="clinic"]"#),
    ("clinic", r#"["amenity"="clinic"]"#),
    ("hotels", r#"["tourism"="hotel"]"#),
    ("hotel", r#"["tourism"="hotel"]"#),
    ("hostels", r#"["tourism"="hostel"]"#),
    ("hostel", r#"["tourism"="hostel"]"#),
    ("museums", r#"["tourism"="museum"]"#),
    ("museum", r#"["tourism"="museum"]"#),
    ("parks", r#"["leisure"="park"]"#),
    ("park", r#"["leisure"="park"]"#),
    ("gyms", r#"["leisure"="fitness_centre"]"#),
    ("gym", r#"["leisure"="fitness_centre"]"#),
    ("libraries", r#"["amenity"="library"]"#),
    ("library", r#"["amenity"="library"]"#),
    ("banks", r#"["amenity"="bank"]"#),
    ("bank", r#"["amenity"="bank"]"#),
    ("atms", r#"["amenity"="atm"]"#),
    ("atm", r#"["amenity"="atm"]"#),
    ("supermarkets", r#"["shop"="supermarket"]"#),
    ("supermarket", r#"["shop"="supermarket"]"#),
    ("grocery stores", r#"["shop"="supermarket"]"#),
    ("grocery store", r#"["shop"="supermarket"]"#),
    ("gas stations", r#"["amenity"="fuel"]"#),
    ("gas station", r#"["amenity"="fuel"]"#),
    ("petrol stations", r#"["amenity"="fuel"]"#),
    ("petrol station", r#"["amenity"="fuel"]"#),
    ("movie theaters", r#"["amenity"="cinema"]"#),
    ("movie theater", r#"["amenity"="cinema"]"#),
    ("cinemas", r#"["amenity"="cinema"]"#),
    ("cinema", r#"["amenity"="cinema"]"#),
    ("theaters", r#"["amenity"="theatre"]"#),
    ("theater", r#"["amenity"="theatre"]"#),
    ("theatres", r#"["amenity"="theatre"]"#),
    ("theatre", r#"["amenity"="theatre"]"#),
    ("train stations", r#"["railway"="station"]"#),
    ("train station", r#"["railway"="station"]"#),
    ("airports", r#"["aeroway"="aerodrome"]"#),
    ("airport", r#"["aeroway"="aerodrome"]"#),
];

/// Splits a natural-language `<amenity> [in|near|around|at] <city>` query into an
/// `(overpass_tag_filter, city)` pair. Returns `None` if no category+city pattern matches.
#[must_use]
pub fn split_amenity_city_query(raw: &str) -> Option<(&'static str, String)> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    for (prefix, tag_filter) in AMENITY_PREFIXES {
        if let Some(rest_lower) = lower.strip_prefix(prefix) {
            if rest_lower.starts_with(char::is_alphanumeric) {
                continue;
            }
            let rest = trimmed[prefix.len()..].trim();
            if rest.is_empty() {
                return None;
            }
            let rest_l = rest.to_ascii_lowercase();
            let city = ["in ", "near ", "around ", "at "]
                .iter()
                .find_map(|prep| rest_l.strip_prefix(prep).map(|_| rest[prep.len()..].trim()))
                .unwrap_or(rest);
            if !city.is_empty() {
                return Some((tag_filter, city.to_string()));
            }
        }
    }
    None
}

fn amenity_tag_filter_for_bare_keyword(raw: &str) -> Option<&'static str> {
    let lower = raw.trim().to_ascii_lowercase();
    AMENITY_PREFIXES
        .iter()
        .find(|(prefix, _)| *prefix == lower)
        .map(|(_, tag_filter)| *tag_filter)
}

fn build_amenity_around_overpass_ql(
    tag_filter: &str,
    lat: f64,
    lon: f64,
    radius_m: u32,
    limit: usize,
) -> String {
    let r = radius_m.clamp(50, 50_000);
    let lim = limit.clamp(1, 50);
    format!(
        "[out:json][timeout:25];nwr{tag_filter}(around:{r},{lat:.6},{lon:.6});out center tags {lim};"
    )
}

fn build_amenity_bbox_overpass_ql(
    tag_filter: &str,
    bbox: (f64, f64, f64, f64),
    limit: usize,
) -> String {
    let (south, west, north, east) = bbox;
    let lim = limit.clamp(1, 50);
    format!(
        "[out:json][timeout:25];nwr{tag_filter}({south:.6},{west:.6},{north:.6},{east:.6});out center tags {lim};"
    )
}

async fn lookup_nominatim_bbox(
    fetcher: &dyn Fetcher,
    city: &str,
) -> SocialResult<Option<(f64, f64, f64, f64)>> {
    let url = format!(
        "https://nominatim.openstreetmap.org/search?q={}&format=jsonv2&limit=1",
        encode_param(city)
    );
    let rows: Vec<Value> = fetch_json(fetcher, api_get(url), "osm_nominatim").await?;
    let Some(first) = rows.first() else {
        return Ok(None);
    };
    let Some(arr) = first.get("boundingbox").and_then(Value::as_array) else {
        return Ok(None);
    };
    if arr.len() != 4 {
        return Ok(None);
    }
    let parse_f = |i: usize| arr[i].as_str().and_then(|s| s.parse::<f64>().ok());
    match (parse_f(0), parse_f(1), parse_f(2), parse_f(3)) {
        (Some(south), Some(north), Some(west), Some(east)) => Ok(Some((south, west, north, east))),
        _ => Ok(None),
    }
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
            } else if let Some((tag_filter, city)) = split_amenity_city_query(trimmed) {
                match lookup_nominatim_bbox(&*fetcher, &city).await {
                    Ok(Some(bbox)) => {
                        let ql = build_amenity_bbox_overpass_ql(tag_filter, bbox, limit);
                        match query_overpass(&*fetcher, &ql, limit).await {
                            Ok(places) if !places.is_empty() => places,
                            Ok(_) => {
                                warnings.push(PlatformDiagnostic::SourceError {
                                    platform: "osm_overpass".to_string(),
                                    detail: format!(
                                        "No POIs found via Overpass for '{trimmed}' inside '{city}' bbox"
                                    ),
                                });
                                Vec::new()
                            }
                            Err(err) => {
                                warnings
                                    .push(crate::util::error_to_diagnostic("osm_overpass", err));
                                Vec::new()
                            }
                        }
                    }
                    Ok(None) => {
                        warnings.push(PlatformDiagnostic::SourceError {
                            platform: "osm_nominatim".to_string(),
                            detail: format!(
                                "Nominatim returned 0 results for city '{city}' in '{trimmed}'; try a more specific place name"
                            ),
                        });
                        Vec::new()
                    }
                    Err(err) => {
                        warnings.push(crate::util::error_to_diagnostic("osm_nominatim", err));
                        Vec::new()
                    }
                }
            } else if let Some(tag_filter) = amenity_tag_filter_for_bare_keyword(trimmed) {
                if let Some(city) = query
                    .city
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    match lookup_nominatim_bbox(&*fetcher, city).await {
                        Ok(Some(bbox)) => {
                            let ql = build_amenity_bbox_overpass_ql(tag_filter, bbox, limit);
                            match query_overpass(&*fetcher, &ql, limit).await {
                                Ok(places) => places,
                                Err(err) => {
                                    warnings.push(crate::util::error_to_diagnostic(
                                        "osm_overpass",
                                        err,
                                    ));
                                    Vec::new()
                                }
                            }
                        }
                        Ok(None) => {
                            warnings.push(PlatformDiagnostic::SourceError {
                                platform: "osm_nominatim".to_string(),
                                detail: format!(
                                    "Nominatim returned 0 results for city '{city}'; try a more specific place name"
                                ),
                            });
                            Vec::new()
                        }
                        Err(err) => {
                            warnings.push(crate::util::error_to_diagnostic("osm_nominatim", err));
                            Vec::new()
                        }
                    }
                } else if let Some((lat, lon)) = query.lat.zip(query.lon) {
                    let ql = build_amenity_around_overpass_ql(tag_filter, lat, lon, 5_000, limit);
                    match query_overpass(&*fetcher, &ql, limit).await {
                        Ok(places) => places,
                        Err(err) => {
                            warnings.push(crate::util::error_to_diagnostic("osm_overpass", err));
                            Vec::new()
                        }
                    }
                } else {
                    warnings.push(PlatformDiagnostic::SourceError {
                        platform: "osm_nominatim".to_string(),
                        detail: format!(
                            "Query '{trimmed}' is a bare amenity keyword without a location (ambiguous). Pass --city <city>, --lat <lat> --lon <lon>, or add a city name like '{trimmed} Seattle'."
                        ),
                    });
                    Vec::new()
                }
            } else {
                let effective_q = match query
                    .city
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    Some(city)
                        if !trimmed
                            .to_ascii_lowercase()
                            .contains(&city.to_ascii_lowercase()) =>
                    {
                        format!("{trimmed}, {city}")
                    }
                    _ => trimmed.to_string(),
                };
                let places = query_nominatim(&*fetcher, &effective_q, limit).await?;
                if places.is_empty() {
                    warnings.push(PlatformDiagnostic::SourceError {
                        platform: "osm_nominatim".to_string(),
                        detail: format!(
                            "Nominatim returned 0 hits for '{effective_q}'; try adding a city name or using --overpass"
                        ),
                    });
                }
                places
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
                website: None,
                phone: None,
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
        .filter_map(|el| {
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
            let tags = el.get("tags")?;
            let name = tags
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())?
                .to_string();
            let non_empty_tag = |primary: &str, fallback: &str| -> Option<String> {
                tags.get(primary)
                    .or_else(|| tags.get(fallback))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            };
            let tag_str = |key: &str| -> Option<&str> {
                tags.get(key)
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            };
            let address = tag_str("addr:full").map(str::to_string).or_else(|| {
                let street_line = match (tag_str("addr:housenumber"), tag_str("addr:street")) {
                    (Some(num), Some(st)) => Some(format!("{num} {st}")),
                    (None, Some(st)) => Some(st.to_string()),
                    (Some(num), None) => Some(num.to_string()),
                    (None, None) => None,
                };
                let mut parts = Vec::new();
                if let Some(s) = street_line {
                    parts.push(s);
                }
                if let Some(city) = tag_str("addr:city") {
                    parts.push(city.to_string());
                }
                if parts.is_empty() {
                    None
                } else {
                    Some(parts.join(", "))
                }
            });
            let category = tags
                .get("amenity")
                .or_else(|| tags.get("shop"))
                .or_else(|| tags.get("craft"))
                .or_else(|| tags.get("public_transport"))
                .or_else(|| tags.get("railway"))
                .and_then(Value::as_str)
                .map(str::to_string);
            Some(MapPlace {
                name,
                lat,
                lon,
                category,
                address,
                website: non_empty_tag("website", "contact:website"),
                phone: non_empty_tag("phone", "contact:phone"),
                source: "osm_overpass".to_string(),
                url: format!("https://www.openstreetmap.org/{osm_type}/{id}"),
            })
        })
        .take(limit)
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
            website: None,
            phone: None,
            source: "google_maps".to_string(),
            url,
        }],
        None,
    ))
}

/// Public Swiss Federal Railways (SBB) open-data transit API base URL (`<= 1 req/s` polite limit).
pub const SBB_OPENDATA_BASE_URL: &str = "https://transport.opendata.ch/v1";

/// Public Deutsche Bahn HAFAS REST v6 API base URL (`<= 1 req/s` polite limit).
pub const DB_TRANSPORT_REST_BASE_URL: &str = "https://v6.db.transport.rest";

/// Public Valhalla open routing endpoint (`<= 1 req/s` polite limit).
pub const VALHALLA_PUBLIC_ROUTE_URL: &str = "https://valhalla1.openstreetmap.de/route";

/// Public OSRM demo routing base URL (`<= 1 req/s` polite limit).
pub const OSRM_PUBLIC_ROUTE_URL: &str = "https://router.project-osrm.org/route/v1";

/// Recommended minimum spacing (ms) between requests to public open-transit/routing endpoints (`<= 1 req/s`).
pub const TRANSIT_POLITE_MIN_INTERVAL_MS: u64 = 1_000;

/// Supported transport mode for Valhalla/OSRM route URL builders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoutingProfile {
    /// Car / driving profile (`auto` in Valhalla, `driving` in OSRM).
    #[default]
    Driving,
    /// Pedestrian profile (`pedestrian` in Valhalla, `foot` in OSRM).
    Walking,
    /// Bicycle profile (`bicycle` in Valhalla, `bike` in OSRM).
    Cycling,
}

impl RoutingProfile {
    /// Valhalla costing identifier.
    #[must_use]
    pub const fn valhalla_costing(self) -> &'static str {
        match self {
            Self::Driving => "auto",
            Self::Walking => "pedestrian",
            Self::Cycling => "bicycle",
        }
    }

    /// OSRM profile path segment.
    #[must_use]
    pub const fn osrm_profile(self) -> &'static str {
        match self {
            Self::Driving => "driving",
            Self::Walking => "foot",
            Self::Cycling => "bike",
        }
    }
}

/// Normalized public transit leg summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransitRouteLeg {
    /// Origin station or stop name.
    pub from: String,
    /// Destination station or stop name.
    pub to: String,
    /// Line or train designation (e.g. `"IC 1"`, `"ICE 502"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// ISO-8601 departure timestamp if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub departure: Option<String>,
    /// ISO-8601 arrival timestamp if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrival: Option<String>,
}

/// Normalized public transit connection from SBB (`transport.opendata.ch`) or DB (`v6.db.transport.rest`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransitConnection {
    /// Source identifier (`"sbb_opendata"` or `"db_transport_rest"`).
    pub source: String,
    /// Origin stop/station name.
    pub from: String,
    /// Destination stop/station name.
    pub to: String,
    /// ISO-8601 departure timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub departure: Option<String>,
    /// ISO-8601 arrival timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrival: Option<String>,
    /// Raw duration label if provided by the upstream API.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
    /// Number of transfers (`0` for direct connections).
    pub transfers: u32,
    /// Individual journey legs.
    #[serde(default)]
    pub legs: Vec<TransitRouteLeg>,
}

/// Normalized distance/duration summary from Valhalla or OSRM routing JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RouteSummary {
    /// Source identifier (`"valhalla"` or `"osrm"`).
    pub source: String,
    /// Total route distance in kilometers.
    pub distance_km: f64,
    /// Estimated travel duration in seconds.
    pub duration_secs: f64,
}

/// Builds a zero-key Swiss SBB `connections` URL (`<= 1 req/s` polite limit).
#[must_use]
pub fn build_sbb_connections_url(from: &str, to: &str, limit: usize) -> String {
    let lim = limit.clamp(1, 16);
    format!(
        "{SBB_OPENDATA_BASE_URL}/connections?from={}&to={}&limit={lim}",
        encode_param(from.trim()),
        encode_param(to.trim())
    )
}

/// Parses JSON from `transport.opendata.ch/v1/connections`.
pub fn parse_sbb_connections_json(
    json: &str,
    limit: usize,
) -> SocialResult<Vec<TransitConnection>> {
    let value: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "sbb-opendata".to_string(),
        detail: format!("invalid SBB connections JSON: {e}"),
    })?;
    let rows = value
        .get("connections")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let lim = limit.clamp(1, 50);
    Ok(rows
        .into_iter()
        .take(lim)
        .map(|c| {
            let from = c
                .pointer("/from/station/name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let to = c
                .pointer("/to/station/name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let departure = c
                .pointer("/from/departure")
                .and_then(Value::as_str)
                .map(str::to_string);
            let arrival = c
                .pointer("/to/arrival")
                .and_then(Value::as_str)
                .map(str::to_string);
            let duration = c
                .get("duration")
                .and_then(Value::as_str)
                .map(str::to_string);
            let transfers = c.get("transfers").and_then(Value::as_u64).unwrap_or(0) as u32;
            let legs = c
                .get("sections")
                .and_then(Value::as_array)
                .map(|secs| {
                    secs.iter()
                        .map(|s| {
                            let leg_from = s
                                .pointer("/departure/station/name")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string();
                            let leg_to = s
                                .pointer("/arrival/station/name")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string();
                            let line = s.get("journey").and_then(|j| {
                                let cat = j.get("category").and_then(Value::as_str).unwrap_or("");
                                let num = j.get("number").and_then(Value::as_str).unwrap_or("");
                                let joined = format!("{cat} {num}").trim().to_string();
                                (!joined.is_empty()).then_some(joined)
                            });
                            TransitRouteLeg {
                                from: leg_from,
                                to: leg_to,
                                line,
                                departure: s
                                    .pointer("/departure/departure")
                                    .and_then(Value::as_str)
                                    .map(str::to_string),
                                arrival: s
                                    .pointer("/arrival/arrival")
                                    .and_then(Value::as_str)
                                    .map(str::to_string),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            TransitConnection {
                source: "sbb_opendata".to_string(),
                from,
                to,
                departure,
                arrival,
                duration,
                transfers,
                legs,
            }
        })
        .collect())
}

/// Builds a zero-key Deutsche Bahn HAFAS v6 `journeys` URL using station EVA/IBNR IDs (`<= 1 req/s` polite limit).
#[must_use]
pub fn build_db_journeys_url(from_id: &str, to_id: &str, results: usize) -> String {
    let lim = results.clamp(1, 20);
    format!(
        "{DB_TRANSPORT_REST_BASE_URL}/journeys?from={}&to={}&results={lim}",
        encode_param(from_id.trim()),
        encode_param(to_id.trim())
    )
}

/// Parses JSON from `v6.db.transport.rest/journeys`.
pub fn parse_db_journeys_json(json: &str, limit: usize) -> SocialResult<Vec<TransitConnection>> {
    let value: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "db-transport-rest".to_string(),
        detail: format!("invalid DB journeys JSON: {e}"),
    })?;
    let rows = value
        .get("journeys")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let lim = limit.clamp(1, 50);
    Ok(rows
        .into_iter()
        .take(lim)
        .map(|j| {
            let legs: Vec<TransitRouteLeg> = j
                .get("legs")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .map(|l| TransitRouteLeg {
                            from: l
                                .pointer("/origin/name")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            to: l
                                .pointer("/destination/name")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            line: l
                                .pointer("/line/name")
                                .and_then(Value::as_str)
                                .map(str::to_string),
                            departure: l
                                .get("departure")
                                .and_then(Value::as_str)
                                .map(str::to_string),
                            arrival: l.get("arrival").and_then(Value::as_str).map(str::to_string),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let from = legs.first().map(|l| l.from.clone()).unwrap_or_default();
            let to = legs.last().map(|l| l.to.clone()).unwrap_or_default();
            let departure = legs.first().and_then(|l| l.departure.clone());
            let arrival = legs.last().and_then(|l| l.arrival.clone());
            let transfers = legs.len().saturating_sub(1) as u32;
            TransitConnection {
                source: "db_transport_rest".to_string(),
                from,
                to,
                departure,
                arrival,
                duration: None,
                transfers,
                legs,
            }
        })
        .collect())
}

/// Builds a zero-key Valhalla GET route URL (`<= 1 req/s` polite limit).
#[must_use]
pub fn build_valhalla_route_url(
    origin_lat: f64,
    origin_lon: f64,
    dest_lat: f64,
    dest_lon: f64,
    profile: RoutingProfile,
) -> String {
    let payload = serde_json::json!({
        "locations": [
            {"lat": origin_lat, "lon": origin_lon},
            {"lat": dest_lat, "lon": dest_lon}
        ],
        "costing": profile.valhalla_costing(),
        "units": "kilometers"
    });
    format!(
        "{VALHALLA_PUBLIC_ROUTE_URL}?json={}",
        encode_param(&payload.to_string())
    )
}

/// Parses a Valhalla route JSON response into a [`RouteSummary`].
pub fn parse_valhalla_route_json(json: &str) -> SocialResult<RouteSummary> {
    let value: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "valhalla".to_string(),
        detail: format!("invalid Valhalla route JSON: {e}"),
    })?;
    let summary = value.pointer("/trip/summary").ok_or(SocialError::Parse {
        source_name: "valhalla".to_string(),
        detail: "missing trip.summary in Valhalla response".into(),
    })?;
    let distance_km = summary
        .get("length")
        .and_then(Value::as_f64)
        .ok_or(SocialError::Parse {
            source_name: "valhalla".to_string(),
            detail: "missing trip.summary.length".into(),
        })?;
    let duration_secs = summary
        .get("time")
        .and_then(Value::as_f64)
        .ok_or(SocialError::Parse {
            source_name: "valhalla".to_string(),
            detail: "missing trip.summary.time".into(),
        })?;
    Ok(RouteSummary {
        source: "valhalla".to_string(),
        distance_km,
        duration_secs,
    })
}

/// Builds a zero-key OSRM route URL (`<= 1 req/s` polite limit).
#[must_use]
pub fn build_osrm_route_url(
    origin_lat: f64,
    origin_lon: f64,
    dest_lat: f64,
    dest_lon: f64,
    profile: RoutingProfile,
) -> String {
    format!(
        "{OSRM_PUBLIC_ROUTE_URL}/{}/{origin_lon:.6},{origin_lat:.6};{dest_lon:.6},{dest_lat:.6}?overview=false",
        profile.osrm_profile()
    )
}

/// Parses an OSRM route JSON response into a [`RouteSummary`].
pub fn parse_osrm_route_json(json: &str) -> SocialResult<RouteSummary> {
    let value: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "osrm".to_string(),
        detail: format!("invalid OSRM route JSON: {e}"),
    })?;
    let route = value.pointer("/routes/0").ok_or(SocialError::Parse {
        source_name: "osrm".to_string(),
        detail: "missing routes[0] in OSRM response".into(),
    })?;
    let distance_m = route
        .get("distance")
        .and_then(Value::as_f64)
        .ok_or(SocialError::Parse {
            source_name: "osrm".to_string(),
            detail: "missing routes[0].distance".into(),
        })?;
    let duration_secs =
        route
            .get("duration")
            .and_then(Value::as_f64)
            .ok_or(SocialError::Parse {
                source_name: "osrm".to_string(),
                detail: "missing routes[0].duration".into(),
            })?;
    Ok(RouteSummary {
        source: "osrm".to_string(),
        distance_km: distance_m / 1_000.0,
        duration_secs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[test]
    fn open_transit_and_routing_builders_and_parsers_work() {
        let sbb_url = build_sbb_connections_url("Zürich HB", "Geneva", 4);
        assert!(sbb_url.starts_with(SBB_OPENDATA_BASE_URL));
        assert!(sbb_url.contains("limit=4"));

        let sbb_json = r#"{
            "connections": [{
                "from": {"station": {"name": "Zürich HB"}, "departure": "2026-01-10T08:00:00+0100"},
                "to": {"station": {"name": "Genève"}, "arrival": "2026-01-10T10:45:00+0100"},
                "duration": "00d02:45:00",
                "transfers": 0,
                "sections": [{
                    "journey": {"category": "IC", "number": "1"},
                    "departure": {"station": {"name": "Zürich HB"}, "departure": "2026-01-10T08:00:00+0100"},
                    "arrival": {"station": {"name": "Genève"}, "arrival": "2026-01-10T10:45:00+0100"}
                }]
            }]
        }"#;
        let sbb = parse_sbb_connections_json(sbb_json, 5).expect("sbb parse");
        assert_eq!(sbb.len(), 1);
        assert_eq!(sbb[0].source, "sbb_opendata");
        assert_eq!(sbb[0].transfers, 0);
        assert_eq!(sbb[0].legs[0].line.as_deref(), Some("IC 1"));

        let db_url = build_db_journeys_url("8011160", "8000261", 3);
        assert!(db_url.starts_with(DB_TRANSPORT_REST_BASE_URL));
        assert!(db_url.contains("results=3"));

        let db_json = r#"{
            "journeys": [{
                "legs": [
                    {"origin": {"name": "Berlin Hbf"}, "destination": {"name": "Erfurt Hbf"}, "line": {"name": "ICE 503"}, "departure": "2026-01-10T07:00:00+01:00", "arrival": "2026-01-10T08:50:00+01:00"},
                    {"origin": {"name": "Erfurt Hbf"}, "destination": {"name": "München Hbf"}, "line": {"name": "ICE 703"}, "departure": "2026-01-10T09:05:00+01:00", "arrival": "2026-01-10T11:20:00+01:00"}
                ]
            }]
        }"#;
        let db = parse_db_journeys_json(db_json, 5).expect("db parse");
        assert_eq!(db.len(), 1);
        assert_eq!(db[0].source, "db_transport_rest");
        assert_eq!(db[0].transfers, 1);
        assert_eq!(db[0].from, "Berlin Hbf");
        assert_eq!(db[0].to, "München Hbf");

        let val_url =
            build_valhalla_route_url(47.3769, 8.5417, 46.2044, 6.1432, RoutingProfile::Cycling);
        assert!(val_url.starts_with(VALHALLA_PUBLIC_ROUTE_URL));
        assert!(val_url.contains("bicycle"));
        let val_sum =
            parse_valhalla_route_json(r#"{"trip":{"summary":{"length":278.4,"time":12600.0}}}"#)
                .expect("valhalla parse");
        assert_eq!(val_sum.source, "valhalla");
        assert!((val_sum.distance_km - 278.4).abs() < 1e-6);

        let osrm_url =
            build_osrm_route_url(47.3769, 8.5417, 46.2044, 6.1432, RoutingProfile::Driving);
        assert!(osrm_url.starts_with(OSRM_PUBLIC_ROUTE_URL));
        assert!(osrm_url.contains("/driving/8.541700,47.376900;6.143200,46.204400"));
        let osrm_sum =
            parse_osrm_route_json(r#"{"routes":[{"distance":278400.0,"duration":10800.0}]}"#)
                .expect("osrm parse");
        assert_eq!(osrm_sum.source, "osrm");
        assert!((osrm_sum.distance_km - 278.4).abs() < 1e-6);
    }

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
    async fn category_city_query_routes_to_overpass_with_nominatim_bbox_and_warns_when_ambiguous() {
        assert_eq!(
            split_amenity_city_query("coffee shops Seattle"),
            Some((r#"["amenity"="cafe"]"#, "Seattle".to_string()))
        );
        assert_eq!(
            split_amenity_city_query("pizza in New York"),
            Some((
                r#"["amenity"~"^(restaurant|fast_food)$"]["cuisine"~"pizza",i]"#,
                "New York".to_string()
            ))
        );
        assert_eq!(split_amenity_city_query("coffee"), None);

        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "nominatim.openstreetmap.org",
                    r#"[{"name":"Seattle","display_name":"Seattle, WA","lat":"47.6","lon":"-122.3","boundingbox":["47.48","47.73","-122.46","-122.22"]}]"#,
                )
                .with_json(
                    "overpass-api.de",
                    r#"{"elements":[{"type":"node","id":99,"lat":47.61,"lon":-122.33,"tags":{"name":"Victrola Coffee","amenity":"cafe"}}]}"#,
                ),
        );
        let res = search_maps(mock.clone(), MapsQuery::new("coffee shops Seattle"))
            .await
            .expect("amenity+city");
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].source, "osm_overpass");
        assert_eq!(res.items[0].name, "Victrola Coffee");

        let bare = search_maps(mock.clone(), MapsQuery::new("coffee"))
            .await
            .expect("bare amenity");
        assert!(
            bare.items.is_empty(),
            "bare 'coffee' must not return Coffee County regions: {:?}",
            bare.items
        );
        assert!(
            bare.warnings
                .iter()
                .any(|w| format!("{w:?}").contains("ambiguous")),
            "expected ambiguity warning for bare 'coffee', got: {:?}",
            bare.warnings
        );

        let mut with_city = MapsQuery::new("coffee");
        with_city.city = Some("Seattle".to_string());
        let city_res = search_maps(mock.clone(), with_city)
            .await
            .expect("bare amenity with city");
        assert_eq!(city_res.items.len(), 1);
        assert_eq!(city_res.items[0].name, "Victrola Coffee");

        let mut with_coords = MapsQuery::new("coffee");
        with_coords.lat = Some(47.61);
        with_coords.lon = Some(-122.33);
        let coord_res = search_maps(mock.clone(), with_coords)
            .await
            .expect("bare amenity with coords");
        assert_eq!(coord_res.items.len(), 1);
        mock.assert_no_fallbacks();
    }

    #[tokio::test]
    async fn overpass_filters_unnamed_pois_and_formats_address() {
        let mock = Arc::new(MockFetcher::new().with_json(
            "overpass-api.de",
            r#"{"elements":[
                {"type":"node","id":10,"lat":37.77,"lon":-122.41,"tags":{"amenity":"cafe"}},
                {"type":"node","id":11,"lat":37.78,"lon":-122.42,"tags":{"name":"Named Cafe","amenity":"cafe","addr:housenumber":"123","addr:street":"Main St","addr:city":"Austin"}},
                {"type":"node","id":12,"lat":37.79,"lon":-122.43,"tags":{"name":"Full Addr Cafe","amenity":"cafe","addr:full":"456 Congress Ave, Austin, TX"}}
            ]}"#,
        ));
        let mut q = MapsQuery::new("cafe");
        q.overpass_ql = Some("[out:json];node[amenity=cafe];out;".to_string());
        let res = search_maps(mock, q).await.expect("overpass");
        assert_eq!(res.items.len(), 2);
        assert_eq!(res.items[0].name, "Named Cafe");
        assert_eq!(res.items[0].address.as_deref(), Some("123 Main St, Austin"));
        assert_eq!(res.items[1].name, "Full Addr Cafe");
        assert_eq!(
            res.items[1].address.as_deref(),
            Some("456 Congress Ave, Austin, TX")
        );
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

    #[tokio::test]
    async fn overpass_extracts_website_and_phone_tags_and_presets_work() {
        let mock = Arc::new(MockFetcher::new().with_json(
            "overpass-api.de",
            r#"{"elements":[
                {"type":"node","id":1,"lat":37.77,"lon":-122.41,"tags":{"name":"Hall A","amenity":"events_venue","website":"https://halla.example","phone":"+1-415-555-0100"}},
                {"type":"way","id":2,"center":{"lat":37.78,"lon":-122.40},"tags":{"name":"Florist B","craft":"florist","contact:website":"https://florist.example","contact:phone":"+1-415-555-0200"}}
            ]}"#,
        ));

        assert_eq!(
            MapPreset::parse("events-venues"),
            Some(MapPreset::EventsVenues)
        );
        assert_eq!(
            MapPreset::parse("events-vendors"),
            Some(MapPreset::EventsVendors)
        );
        assert_eq!(MapPreset::parse("transit"), Some(MapPreset::Transit));
        assert_eq!(MapPreset::parse("unknown"), None);

        let transit_ql = build_preset_overpass_ql(MapPreset::Transit, 37.77, -122.41, 1000);
        assert!(transit_ql.contains("public_transport"));
        assert!(transit_ql.contains("bus_stop"));

        let q = maps_query_for_preset(MapPreset::EventsVenues, 37.77, -122.41, 1500, 10);
        assert!(
            q.overpass_ql
                .as_deref()
                .unwrap_or("")
                .contains("events_venue")
        );

        let res = search_maps(mock.clone(), q)
            .await
            .expect("overpass presets");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 2);
        assert_eq!(
            res.items[0].website.as_deref(),
            Some("https://halla.example")
        );
        assert_eq!(res.items[0].phone.as_deref(), Some("+1-415-555-0100"));
        assert_eq!(
            res.items[1].website.as_deref(),
            Some("https://florist.example")
        );
        assert_eq!(res.items[1].phone.as_deref(), Some("+1-415-555-0200"));
        assert_eq!(res.items[1].lat, Some(37.78));
    }

    #[test]
    fn filter_missing_website_retains_only_places_without_website() {
        let mk = |name: &str, website: Option<&str>| MapPlace {
            name: name.to_string(),
            lat: None,
            lon: None,
            category: None,
            address: None,
            website: website.map(str::to_string),
            phone: None,
            source: "osm_overpass".to_string(),
            url: "https://www.openstreetmap.org/node/1".to_string(),
        };
        let filtered = filter_missing_website(vec![
            mk("None Site", None),
            mk("Empty Site", Some("")),
            mk("Blank Site", Some("   ")),
            mk("Has Site", Some("https://example.com")),
        ]);
        let names: Vec<&str> = filtered.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["None Site", "Empty Site", "Blank Site"]);
    }
}
