//! Optional `--cdp-url` rendered `getComputedStyle` tier (Tier 2).

use std::collections::BTreeMap;

use bs_core::{
    Result,
    traits::{FetchRequest, Fetcher, HttpMethod},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::DesignSpec;

/// Computed style snapshot returned from a CDP bridge or target inspection endpoint.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CdpComputedOverlay {
    /// Computed semantic colors (e.g. `primary`, `background`, `text`).
    pub colors: BTreeMap<String, String>,
    /// Computed body font family.
    pub body_font: Option<String>,
    /// Computed body font size.
    pub body_size: Option<String>,
}

/// Queries an HTTP CDP endpoint (e.g., `/json/version` or custom computed-style bridge)
/// using `req.allow_fallbacks = false`. Returns `Ok(None)` if no rendered snapshot is exposed.
pub async fn query_cdp_computed_styles(
    fetcher: &dyn Fetcher,
    cdp_url: &str,
    target_url: &str,
) -> Result<Option<CdpComputedOverlay>> {
    let base = cdp_url.trim_end_matches('/');
    let encoded = url::form_urlencoded::byte_serialize(target_url.as_bytes()).collect::<String>();
    let probe_url = format!("{base}/json/computed-styles?url={encoded}");

    let req = FetchRequest {
        url: probe_url,
        method: HttpMethod::Get,
        allow_fallbacks: false,
        solve_challenges: false,
        headers: vec![("Accept".to_string(), "application/json".to_string())],
        ..Default::default()
    };

    let resp = fetcher.fetch(req).await?;
    if resp.status >= 400 {
        return Ok(None);
    }
    let Ok(val) = serde_json::from_slice::<Value>(&resp.body) else {
        return Ok(None);
    };

    let mut overlay = CdpComputedOverlay::default();
    if let Some(obj) = val["colors"].as_object() {
        for (k, v) in obj {
            if let Some(s) = v.as_str() {
                overlay.colors.insert(k.clone(), s.to_string());
            }
        }
    }
    overlay.body_font = val["body_font"].as_str().map(ToString::to_string);
    overlay.body_size = val["body_size"].as_str().map(ToString::to_string);

    Ok(Some(overlay))
}

/// Merges rendered `getComputedStyle` tokens over static CSS tokens.
pub fn merge_cdp_overlay(spec: &mut DesignSpec, overlay: &CdpComputedOverlay) {
    for (role, color) in &overlay.colors {
        spec.colors.semantic.insert(role.clone(), color.clone());
    }
    if let Some(font) = &overlay.body_font
        && let Some(body) = spec
            .typography
            .styles
            .iter_mut()
            .find(|s| s.context == "body")
    {
        body.family = font.clone();
    }
    if let Some(size) = &overlay.body_size
        && let Some(body) = spec
            .typography
            .styles
            .iter_mut()
            .find(|s| s.context == "body")
    {
        body.size = size.clone();
    }
}
