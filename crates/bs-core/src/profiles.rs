#![forbid(unsafe_code)]
//! Browser TLS/HTTP2 impersonation profiles, coherent persona matrix, sticky per-domain
//! rotation, and runtime cross-signal coherence auditing.

use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use wreq::IntoEmulation;
use wreq_util::{Emulation, Platform, Profile};

use crate::traits::ImpersonateProfile;

/// Fallback `User-Agent` used when impersonation is disabled and no caller UA is set.
pub const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/149.0.0.0 Safari/537.36";

/// Default desktop browser headers used when `stealthy_headers` is enabled without
/// TLS/H2 impersonation.
pub const STEALTH_DEFAULT_HEADERS: &[(&str, &str)] = &[
    ("user-agent", DEFAULT_USER_AGENT),
    (
        "accept",
        "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8",
    ),
    ("accept-language", "en-US,en;q=0.9"),
    ("upgrade-insecure-requests", "1"),
    ("sec-fetch-dest", "document"),
    ("sec-fetch-mode", "navigate"),
    ("sec-fetch-site", "cross-site"),
    ("sec-fetch-user", "?1"),
];

/// Maximum number of distinct domains tracked by a [`PersonaRing`].
const MAX_TRACKED_DOMAINS: usize = 4096;

/// Default cooldown applied to a persona on a domain after HTTP `403` or `429`.
pub const DEFAULT_PERSONA_COOLDOWN: Duration = Duration::from_secs(300);

/// Common multi-label public suffixes used by [`persona_domain_key`].
const MULTI_PART_SUFFIXES: &[&str] = &[
    "co.uk", "org.uk", "gov.uk", "ac.uk", "net.uk", "com.au", "net.au", "org.au", "edu.au",
    "co.jp", "ne.jp", "or.jp", "go.jp", "ac.jp", "com.br", "net.br", "org.br", "co.nz", "com.cn",
    "co.in", "net.in", "org.in", "co.kr", "com.mx", "com.sg", "co.za",
];

/// Browser engine family used to lock secondary headers (`sec-ch-ua*`, UA tokens).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BrowserFamily {
    /// Google Chrome (Chromium engine — emits `sec-ch-ua*`).
    Chrome,
    /// Microsoft Edge (Chromium engine — emits `sec-ch-ua*`).
    Edge,
    /// Mozilla Firefox (Gecko engine — never emits `sec-ch-ua*`).
    Firefox,
    /// Apple Safari (WebKit engine — never emits `sec-ch-ua*`, macOS/iOS only).
    Safari,
}

impl BrowserFamily {
    /// Returns `true` for Chromium-based browsers that legitimately send `sec-ch-ua*` headers.
    #[must_use]
    pub const fn is_chromium(self) -> bool {
        matches!(self, Self::Chrome | Self::Edge)
    }
}

/// Coherent desktop browser persona pairing a supported `(Profile, Platform)` combo
/// with exact-version Client Hints and matching `User-Agent` / `Accept-Language`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Persona {
    /// Stable identifier for logging, cooldown tracking, and tests.
    pub id: &'static str,
    /// Browser engine family.
    pub family: BrowserFamily,
    /// Underlying `wreq-util` TLS/H2 fingerprint profile.
    pub profile: Profile,
    /// Operating system platform paired with `profile`.
    pub platform: Platform,
    /// Major browser version string (matches `sec-ch-ua` and `User-Agent`).
    pub major_version: &'static str,
    /// Full browser version string (matches `User-Agent`).
    pub full_version: &'static str,
    /// Exact `User-Agent` header value coherent with `(profile, platform)`.
    pub user_agent: &'static str,
    /// Natural `Accept-Language` header value.
    pub accept_language: &'static str,
}

impl Persona {
    /// Converts this persona into a [`wreq::Emulation`] preset.
    #[must_use]
    pub fn to_emulation(self) -> wreq::Emulation {
        Emulation::builder()
            .profile(self.profile)
            .platform(self.platform)
            .build()
            .into_emulation()
    }

    /// Returns family-locked secondary headers without navigation context.
    #[must_use]
    pub fn secondary_headers(self) -> Vec<(&'static str, String)> {
        self.contextual_headers(None, None)
    }

    /// Returns family-locked secondary headers with contextual `sec-fetch-site` and `Referer`.
    ///
    /// Chromium personas (`Chrome`/`Edge`) emit exact-version `sec-ch-ua`,
    /// `sec-ch-ua-mobile`, and `sec-ch-ua-platform`. Non-Chromium personas
    /// (`Firefox`/`Safari`) never emit `sec-ch-ua*` headers.
    #[must_use]
    pub fn contextual_headers(
        self,
        target_url: Option<&str>,
        referer: Option<&str>,
    ) -> Vec<(&'static str, String)> {
        let mut headers = Vec::with_capacity(10);

        if self.family.is_chromium() {
            headers.push((
                "sec-ch-ua",
                chromium_sec_ch_ua(self.family, self.major_version),
            ));
            headers.push(("sec-ch-ua-mobile", "?0".to_string()));
            headers.push((
                "sec-ch-ua-platform",
                sec_ch_ua_platform(self.platform).to_string(),
            ));
        }

        headers.push(("upgrade-insecure-requests", "1".to_string()));
        headers.push(("user-agent", self.user_agent.to_string()));
        headers.push(("accept", accept_for_family(self.family).to_string()));
        headers.push(("accept-language", self.accept_language.to_string()));
        headers.push((
            "sec-fetch-site",
            compute_sec_fetch_site(target_url, referer).to_string(),
        ));
        headers.push(("sec-fetch-mode", "navigate".to_string()));
        headers.push(("sec-fetch-user", "?1".to_string()));
        headers.push(("sec-fetch-dest", "document".to_string()));

        if let Some(ref_url) = referer.filter(|s| !s.trim().is_empty()) {
            headers.push(("referer", ref_url.to_string()));
        }

        headers
    }

    /// Returns `true` if `(profile, platform)` is a real, shippable desktop combination.
    #[must_use]
    pub const fn is_valid_combo(profile: Profile, platform: Platform) -> bool {
        match family_of_profile(profile) {
            Some(BrowserFamily::Safari) => {
                if is_mobile_safari(profile) {
                    matches!(platform, Platform::IOS)
                } else {
                    matches!(platform, Platform::MacOS)
                }
            }
            Some(BrowserFamily::Chrome | BrowserFamily::Edge | BrowserFamily::Firefox) => {
                matches!(
                    platform,
                    Platform::Windows | Platform::MacOS | Platform::Linux
                )
            }
            None => false,
        }
    }
}

/// Curated matrix of valid desktop `(Profile, Platform)` personas supported by `wreq-util`.
///
/// Zero impossible combinations are included (for example, Safari is strictly paired with
/// `Platform::MacOS`, never `Windows` or `Linux`).
pub const PERSONA_MATRIX: &[Persona] = &[
    // Chrome 149 / 148 / 147 × Windows / macOS / Linux
    Persona {
        id: "chrome149-win",
        family: BrowserFamily::Chrome,
        profile: Profile::Chrome149,
        platform: Platform::Windows,
        major_version: "149",
        full_version: "149.0.0.0",
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/149.0.0.0 Safari/537.36",
        accept_language: "en-US,en;q=0.9",
    },
    Persona {
        id: "chrome149-mac",
        family: BrowserFamily::Chrome,
        profile: Profile::Chrome149,
        platform: Platform::MacOS,
        major_version: "149",
        full_version: "149.0.0.0",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/149.0.0.0 Safari/537.36",
        accept_language: "en-US,en;q=0.9",
    },
    Persona {
        id: "chrome149-linux",
        family: BrowserFamily::Chrome,
        profile: Profile::Chrome149,
        platform: Platform::Linux,
        major_version: "149",
        full_version: "149.0.0.0",
        user_agent: "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/149.0.0.0 Safari/537.36",
        accept_language: "en-US,en;q=0.9",
    },
    Persona {
        id: "chrome148-win",
        family: BrowserFamily::Chrome,
        profile: Profile::Chrome148,
        platform: Platform::Windows,
        major_version: "148",
        full_version: "148.0.0.0",
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36",
        accept_language: "en-US,en;q=0.9,en-GB;q=0.8",
    },
    Persona {
        id: "chrome148-mac",
        family: BrowserFamily::Chrome,
        profile: Profile::Chrome148,
        platform: Platform::MacOS,
        major_version: "148",
        full_version: "148.0.0.0",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36",
        accept_language: "en-US,en;q=0.9",
    },
    Persona {
        id: "chrome148-linux",
        family: BrowserFamily::Chrome,
        profile: Profile::Chrome148,
        platform: Platform::Linux,
        major_version: "148",
        full_version: "148.0.0.0",
        user_agent: "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36",
        accept_language: "en-US,en;q=0.9",
    },
    Persona {
        id: "chrome147-win",
        family: BrowserFamily::Chrome,
        profile: Profile::Chrome147,
        platform: Platform::Windows,
        major_version: "147",
        full_version: "147.0.0.0",
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.0.0 Safari/537.36",
        accept_language: "en-US,en;q=0.9",
    },
    Persona {
        id: "chrome147-mac",
        family: BrowserFamily::Chrome,
        profile: Profile::Chrome147,
        platform: Platform::MacOS,
        major_version: "147",
        full_version: "147.0.0.0",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.0.0 Safari/537.36",
        accept_language: "en-GB,en-US;q=0.9,en;q=0.8",
    },
    Persona {
        id: "chrome147-linux",
        family: BrowserFamily::Chrome,
        profile: Profile::Chrome147,
        platform: Platform::Linux,
        major_version: "147",
        full_version: "147.0.0.0",
        user_agent: "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.0.0 Safari/537.36",
        accept_language: "en-US,en;q=0.9",
    },
    // Edge 148 / 147 × Windows / macOS / Linux
    Persona {
        id: "edge148-win",
        family: BrowserFamily::Edge,
        profile: Profile::Edge148,
        platform: Platform::Windows,
        major_version: "148",
        full_version: "148.0.0.0",
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36 Edg/148.0.0.0",
        accept_language: "en-US,en;q=0.9",
    },
    Persona {
        id: "edge148-mac",
        family: BrowserFamily::Edge,
        profile: Profile::Edge148,
        platform: Platform::MacOS,
        major_version: "148",
        full_version: "148.0.0.0",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36 Edg/148.0.0.0",
        accept_language: "en-US,en;q=0.9",
    },
    Persona {
        id: "edge148-linux",
        family: BrowserFamily::Edge,
        profile: Profile::Edge148,
        platform: Platform::Linux,
        major_version: "148",
        full_version: "148.0.0.0",
        user_agent: "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36 Edg/148.0.0.0",
        accept_language: "en-US,en;q=0.9",
    },
    Persona {
        id: "edge147-win",
        family: BrowserFamily::Edge,
        profile: Profile::Edge147,
        platform: Platform::Windows,
        major_version: "147",
        full_version: "147.0.0.0",
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.0.0 Safari/537.36 Edg/147.0.0.0",
        accept_language: "en-US,en;q=0.9,en-GB;q=0.8",
    },
    Persona {
        id: "edge147-mac",
        family: BrowserFamily::Edge,
        profile: Profile::Edge147,
        platform: Platform::MacOS,
        major_version: "147",
        full_version: "147.0.0.0",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.0.0 Safari/537.36 Edg/147.0.0.0",
        accept_language: "en-US,en;q=0.9",
    },
    Persona {
        id: "edge147-linux",
        family: BrowserFamily::Edge,
        profile: Profile::Edge147,
        platform: Platform::Linux,
        major_version: "147",
        full_version: "147.0.0.0",
        user_agent: "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.0.0 Safari/537.36 Edg/147.0.0.0",
        accept_language: "en-US,en;q=0.9",
    },
    // Firefox 151 / 150 / 149 × Windows / macOS / Linux
    Persona {
        id: "firefox151-win",
        family: BrowserFamily::Firefox,
        profile: Profile::Firefox151,
        platform: Platform::Windows,
        major_version: "151",
        full_version: "151.0",
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:151.0) Gecko/20100101 Firefox/151.0",
        accept_language: "en-US,en;q=0.5",
    },
    Persona {
        id: "firefox151-mac",
        family: BrowserFamily::Firefox,
        profile: Profile::Firefox151,
        platform: Platform::MacOS,
        major_version: "151",
        full_version: "151.0",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:151.0) Gecko/20100101 Firefox/151.0",
        accept_language: "en-US,en;q=0.5",
    },
    Persona {
        id: "firefox151-linux",
        family: BrowserFamily::Firefox,
        profile: Profile::Firefox151,
        platform: Platform::Linux,
        major_version: "151",
        full_version: "151.0",
        user_agent: "Mozilla/5.0 (X11; Linux x86_64; rv:151.0) Gecko/20100101 Firefox/151.0",
        accept_language: "en-US,en;q=0.5",
    },
    Persona {
        id: "firefox150-win",
        family: BrowserFamily::Firefox,
        profile: Profile::Firefox150,
        platform: Platform::Windows,
        major_version: "150",
        full_version: "150.0",
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:150.0) Gecko/20100101 Firefox/150.0",
        accept_language: "en-US,en;q=0.5",
    },
    Persona {
        id: "firefox150-mac",
        family: BrowserFamily::Firefox,
        profile: Profile::Firefox150,
        platform: Platform::MacOS,
        major_version: "150",
        full_version: "150.0",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:150.0) Gecko/20100101 Firefox/150.0",
        accept_language: "en-US,en;q=0.5",
    },
    Persona {
        id: "firefox150-linux",
        family: BrowserFamily::Firefox,
        profile: Profile::Firefox150,
        platform: Platform::Linux,
        major_version: "150",
        full_version: "150.0",
        user_agent: "Mozilla/5.0 (X11; Linux x86_64; rv:150.0) Gecko/20100101 Firefox/150.0",
        accept_language: "en-US,en;q=0.5",
    },
    Persona {
        id: "firefox149-win",
        family: BrowserFamily::Firefox,
        profile: Profile::Firefox149,
        platform: Platform::Windows,
        major_version: "149",
        full_version: "149.0",
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:149.0) Gecko/20100101 Firefox/149.0",
        accept_language: "en-US,en;q=0.5",
    },
    Persona {
        id: "firefox149-mac",
        family: BrowserFamily::Firefox,
        profile: Profile::Firefox149,
        platform: Platform::MacOS,
        major_version: "149",
        full_version: "149.0",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:149.0) Gecko/20100101 Firefox/149.0",
        accept_language: "en-GB,en;q=0.5",
    },
    Persona {
        id: "firefox149-linux",
        family: BrowserFamily::Firefox,
        profile: Profile::Firefox149,
        platform: Platform::Linux,
        major_version: "149",
        full_version: "149.0",
        user_agent: "Mozilla/5.0 (X11; Linux x86_64; rv:149.0) Gecko/20100101 Firefox/149.0",
        accept_language: "en-US,en;q=0.5",
    },
    // Safari 26.4 / 26.3 / 26.2 × macOS only
    Persona {
        id: "safari26.4-mac",
        family: BrowserFamily::Safari,
        profile: Profile::Safari26_4,
        platform: Platform::MacOS,
        major_version: "26",
        full_version: "26.4",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.4 Safari/605.1.15",
        accept_language: "en-US,en;q=0.9",
    },
    Persona {
        id: "safari26.3-mac",
        family: BrowserFamily::Safari,
        profile: Profile::Safari26_3,
        platform: Platform::MacOS,
        major_version: "26",
        full_version: "26.3",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.3 Safari/605.1.15",
        accept_language: "en-US,en;q=0.9",
    },
    Persona {
        id: "safari26.2-mac",
        family: BrowserFamily::Safari,
        profile: Profile::Safari26_2,
        platform: Platform::MacOS,
        major_version: "26",
        full_version: "26.2",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.2 Safari/605.1.15",
        accept_language: "en-US,en;q=0.9",
    },
];

/// Converts an [`ImpersonateProfile`] into a [`wreq::Emulation`] preset.
///
/// Returns `None` for [`ImpersonateProfile::None`].
///
/// # Examples
///
/// ```
/// use bs_core::profiles::to_emulation;
/// use bs_core::ImpersonateProfile;
///
/// assert!(to_emulation(ImpersonateProfile::Safari).is_some());
/// assert!(to_emulation(ImpersonateProfile::Chrome).is_some());
/// assert!(to_emulation(ImpersonateProfile::Firefox).is_some());
/// assert!(to_emulation(ImpersonateProfile::Edge).is_some());
/// assert!(to_emulation(ImpersonateProfile::Random).is_some());
/// assert!(to_emulation(ImpersonateProfile::None).is_none());
/// ```
#[must_use]
pub fn to_emulation(profile: ImpersonateProfile) -> Option<wreq::Emulation> {
    let emulation = match profile {
        ImpersonateProfile::Safari => Emulation::builder()
            .profile(Profile::Safari26_4)
            .platform(Platform::MacOS)
            .build(),
        ImpersonateProfile::Chrome => Emulation::builder()
            .profile(Profile::Chrome149)
            .platform(Platform::Windows)
            .build(),
        ImpersonateProfile::Firefox => Emulation::builder()
            .profile(Profile::Firefox151)
            .platform(Platform::Windows)
            .build(),
        ImpersonateProfile::Edge => Emulation::builder()
            .profile(Profile::Edge148)
            .platform(Platform::Windows)
            .build(),
        ImpersonateProfile::Random => Emulation::weighted_random(),
        ImpersonateProfile::None => return None,
    };
    Some(emulation.into_emulation())
}

/// Returns the default canonical [`Persona`] for a fixed [`ImpersonateProfile`].
#[must_use]
pub fn persona_for_profile(profile: ImpersonateProfile) -> Option<&'static Persona> {
    let id = match profile {
        ImpersonateProfile::Chrome => "chrome149-win",
        ImpersonateProfile::Edge => "edge148-win",
        ImpersonateProfile::Firefox => "firefox151-win",
        ImpersonateProfile::Safari => "safari26.4-mac",
        ImpersonateProfile::Random | ImpersonateProfile::None => return None,
    };
    PERSONA_MATRIX.iter().find(|p| p.id == id)
}

/// Extracts a normalized registrable domain key (`eTLD+1` heuristic) from a URL or bare host.
#[must_use]
pub fn persona_domain_key(url_or_host: &str) -> String {
    let raw = url_or_host.trim();
    let host = if let Ok(parsed) = url::Url::parse(raw) {
        parsed.host_str().unwrap_or(raw).to_string()
    } else {
        raw.split('/').next().unwrap_or(raw).to_string()
    };
    let clean = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let host_no_port = if clean.contains(':') && clean.parse::<std::net::IpAddr>().is_err() {
        clean.split(':').next().unwrap_or(&clean)
    } else {
        &clean
    };
    if host_no_port.parse::<std::net::IpAddr>().is_ok() || !host_no_port.contains('.') {
        return host_no_port.to_string();
    }
    let labels: Vec<&str> = host_no_port.split('.').collect();
    if labels.len() <= 2 {
        return host_no_port.to_string();
    }
    let tail2 = format!("{}.{}", labels[labels.len() - 2], labels[labels.len() - 1]);
    if MULTI_PART_SUFFIXES.contains(&tail2.as_str()) && labels.len() >= 3 {
        format!("{}.{}", labels[labels.len() - 3], tail2)
    } else {
        tail2
    }
}

/// Audits runtime header consistency against a [`Persona`] to catch fingerprint contradictions.
///
/// Returns `Ok(())` when all signals agree, or `Err(issues)` listing every detected mismatch
/// (for example: Safari paired with Windows, Firefox/Safari emitting `sec-ch-ua*`, or a
/// `User-Agent` / `sec-ch-ua-platform` mismatch).
pub fn audit_persona_coherence(
    persona: &Persona,
    headers: &[(String, String)],
) -> std::result::Result<(), Vec<String>> {
    let mut issues = Vec::new();

    if !Persona::is_valid_combo(persona.profile, persona.platform) {
        issues.push(format!(
            "invalid (profile, platform) combo for persona '{}': {:?} on {:?}",
            persona.id, persona.profile, persona.platform
        ));
    }

    if family_of_profile(persona.profile) != Some(persona.family) {
        issues.push(format!(
            "persona '{}' family {:?} does not match profile {:?}",
            persona.id, persona.family, persona.profile
        ));
    }

    let expected_platform_ch = sec_ch_ua_platform(persona.platform);

    for (name, value) in headers {
        let lower_name = name.to_ascii_lowercase();

        if lower_name.starts_with("sec-ch-ua") {
            if !persona.family.is_chromium() {
                issues.push(format!(
                    "non-Chromium persona '{}' ({:?}) must not emit header '{name}'",
                    persona.id, persona.family
                ));
                continue;
            }
            if lower_name == "sec-ch-ua"
                && !value.contains(&format!("v=\"{}\"", persona.major_version))
            {
                issues.push(format!(
                    "sec-ch-ua '{value}' does not match persona '{}' major version '{}'",
                    persona.id, persona.major_version
                ));
            }
            if lower_name == "sec-ch-ua-platform" && value.trim() != expected_platform_ch {
                issues.push(format!(
                    "sec-ch-ua-platform '{value}' does not match persona '{}' platform {:?}",
                    persona.id, persona.platform
                ));
            }
            if lower_name == "sec-ch-ua-mobile" && value.trim() != "?0" {
                issues.push(format!(
                    "desktop persona '{}' emitted mobile hint sec-ch-ua-mobile='{value}'",
                    persona.id
                ));
            }
        }

        if lower_name == "user-agent" {
            match persona.family {
                BrowserFamily::Chrome => {
                    if !value.contains("Chrome/")
                        || value.contains("Edg/")
                        || value.contains("Firefox/")
                    {
                        issues.push(format!(
                            "Chrome persona '{}' has contradictory user-agent '{value}'",
                            persona.id
                        ));
                    }
                }
                BrowserFamily::Edge => {
                    if !value.contains("Edg/") || value.contains("Firefox/") {
                        issues.push(format!(
                            "Edge persona '{}' has contradictory user-agent '{value}'",
                            persona.id
                        ));
                    }
                }
                BrowserFamily::Firefox => {
                    if !value.contains("Firefox/") || value.contains("Chrome/") {
                        issues.push(format!(
                            "Firefox persona '{}' has contradictory user-agent '{value}'",
                            persona.id
                        ));
                    }
                }
                BrowserFamily::Safari => {
                    if !value.contains("Safari/")
                        || value.contains("Chrome/")
                        || value.contains("Edg/")
                    {
                        issues.push(format!(
                            "Safari persona '{}' has contradictory user-agent '{value}'",
                            persona.id
                        ));
                    }
                }
            }

            let os_ok = match persona.platform {
                Platform::Windows => value.contains("Windows NT"),
                Platform::MacOS => value.contains("Macintosh"),
                Platform::Linux => value.contains("Linux"),
                Platform::Android => value.contains("Android"),
                Platform::IOS => value.contains("iPhone") || value.contains("iPad"),
                _ => false,
            };
            if !os_ok {
                issues.push(format!(
                    "persona '{}' user-agent OS does not match platform {:?}",
                    persona.id, persona.platform
                ));
            }
        }
    }

    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    }
}

/// Returns `true` when HTTP `status` warrants rotating the domain's sticky persona.
///
/// Explicitly returns `false` for `401` (paywalls / auth prompts are not TLS fingerprint blocks).
#[must_use]
pub const fn should_rotate_for_status(status: u16) -> bool {
    matches!(status, 403 | 429)
}

#[derive(Debug, Clone)]
struct DomainPersonaState {
    active_idx: usize,
    stats: Vec<(f64, f64)>, // (alpha, beta) per persona
    cooldowns: HashMap<usize, Instant>,
    rng_state: u64,
}

impl DomainPersonaState {
    fn new(persona_count: usize, seed: u64) -> Self {
        let active_idx = if persona_count == 0 {
            0
        } else {
            (seed as usize) % persona_count
        };
        Self {
            active_idx,
            stats: vec![(1.0, 1.0); persona_count],
            cooldowns: HashMap::new(),
            rng_state: seed ^ 0x9e37_79b9_7f4a_7c15,
        }
    }

    fn next_unit(&mut self) -> f64 {
        let mut x = self.rng_state;
        if x == 0 {
            x = 0x517c_c1b7_2722_0a95;
        }
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        ((x >> 11) as f64) / ((1u64 << 53) as f64)
    }

    fn sample_beta_score(&mut self, alpha: f64, beta: f64) -> f64 {
        // Lightweight pure-Rust Thompson-style score combining posterior mean with
        // variance-scaled exploration so low-sample personas remain explorable.
        let mean = alpha / (alpha + beta);
        let var = (alpha * beta) / ((alpha + beta).powi(2) * (alpha + beta + 1.0));
        let std_dev = var.sqrt();
        // Approximate zero-mean unit variance via Irwin-Hall (sum of 3 uniforms centered).
        let z = (self.next_unit() + self.next_unit() + self.next_unit() - 1.5) * 2.0;
        (mean + z * std_dev).clamp(0.0, 1.0)
    }

    fn select_best_available(&mut self, exclude_idx: Option<usize>, now: Instant) -> usize {
        self.cooldowns.retain(|_, until| *until > now);
        let count = self.stats.len();
        if count == 0 {
            return 0;
        }
        let mut best_idx = None;
        let mut best_score = f64::NEG_INFINITY;
        for idx in 0..count {
            if Some(idx) == exclude_idx && count > 1 {
                continue;
            }
            if self.cooldowns.contains_key(&idx) {
                continue;
            }
            let (a, b) = self.stats[idx];
            let score = self.sample_beta_score(a, b);
            if score > best_score {
                best_score = score;
                best_idx = Some(idx);
            }
        }
        if let Some(idx) = best_idx {
            return idx;
        }
        // All personas are cooling down: choose the one whose cooldown expires earliest.
        self.cooldowns
            .iter()
            .filter(|(idx, _)| Some(**idx) != exclude_idx || count == 1)
            .min_by_key(|(_, until)| *until)
            .map(|(idx, _)| *idx)
            .unwrap_or(self.active_idx)
    }
}

/// Sticky-per-domain persona ring with Thompson-style scoring and `403`/`429` cooldown rotation.
///
/// Keyed by [`persona_domain_key`] (`eTLD+1` heuristic) so TLS, HTTP/2, and header signals
/// remain coherent per host until a `403` or `429` triggers rotation. Never rotates on `401`.
#[derive(Debug)]
pub struct PersonaRing {
    personas: &'static [Persona],
    domains: Mutex<HashMap<String, DomainPersonaState>>,
}

impl Default for PersonaRing {
    fn default() -> Self {
        Self::new()
    }
}

impl PersonaRing {
    /// Creates a ring backed by [`PERSONA_MATRIX`].
    #[must_use]
    pub fn new() -> Self {
        Self::with_personas(PERSONA_MATRIX)
    }

    /// Creates a ring backed by a caller-supplied persona slice.
    #[must_use]
    pub fn with_personas(personas: &'static [Persona]) -> Self {
        Self {
            personas,
            domains: Mutex::new(HashMap::new()),
        }
    }

    /// Returns the sticky [`Persona`] currently assigned to `url_or_host`.
    #[must_use]
    pub fn persona_for(&self, url_or_host: &str) -> &'static Persona {
        self.persona_for_at(url_or_host, Instant::now())
    }

    /// Returns the sticky [`Persona`] assigned to `url_or_host` at timestamp `now`.
    #[must_use]
    pub fn persona_for_at(&self, url_or_host: &str, now: Instant) -> &'static Persona {
        let key = persona_domain_key(url_or_host);
        let mut guard = self
            .domains
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let state = Self::entry_mut(&mut guard, &key, self.personas.len());
        state.cooldowns.retain(|_, until| *until > now);
        if state.cooldowns.contains_key(&state.active_idx) {
            state.active_idx = state.select_best_available(Some(state.active_idx), now);
        }
        &self.personas[state.active_idx]
    }

    /// Records an HTTP outcome for `persona_id` on `url_or_host`.
    ///
    /// Returns `true` if the active persona was rotated (only on `403`/`429`).
    /// Explicitly returns `false` on `401` so paywalls/auth prompts never trigger rotation.
    pub fn record_outcome(
        &self,
        url_or_host: &str,
        persona_id: &str,
        status: u16,
        cooldown: Duration,
    ) -> bool {
        self.record_outcome_at(url_or_host, persona_id, status, cooldown, Instant::now())
    }

    /// Deterministic timestamp variant of [`Self::record_outcome`] for unit tests.
    pub fn record_outcome_at(
        &self,
        url_or_host: &str,
        persona_id: &str,
        status: u16,
        cooldown: Duration,
        now: Instant,
    ) -> bool {
        if status == 401 {
            return false;
        }
        let Some(idx) = self.personas.iter().position(|p| p.id == persona_id) else {
            return false;
        };
        let key = persona_domain_key(url_or_host);
        let mut guard = self
            .domains
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let state = Self::entry_mut(&mut guard, &key, self.personas.len());

        if (200..300).contains(&status) || status == 304 {
            state.stats[idx].0 += 1.0;
            return false;
        }
        if should_rotate_for_status(status) {
            state.stats[idx].1 += 1.0;
            state.cooldowns.insert(idx, now + cooldown);
            if state.active_idx == idx {
                state.active_idx = state.select_best_available(Some(idx), now);
                return self.personas.len() > 1;
            }
        }
        false
    }

    /// Returns `true` if `persona_id` is currently cooling down on `url_or_host`.
    #[must_use]
    pub fn in_cooldown(&self, url_or_host: &str, persona_id: &str) -> bool {
        self.in_cooldown_at(url_or_host, persona_id, Instant::now())
    }

    /// Deterministic timestamp variant of [`Self::in_cooldown`] for unit tests.
    #[must_use]
    pub fn in_cooldown_at(&self, url_or_host: &str, persona_id: &str, now: Instant) -> bool {
        let Some(idx) = self.personas.iter().position(|p| p.id == persona_id) else {
            return false;
        };
        let key = persona_domain_key(url_or_host);
        let guard = self
            .domains
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard
            .get(&key)
            .and_then(|s| s.cooldowns.get(&idx))
            .is_some_and(|until| *until > now)
    }

    fn entry_mut<'a>(
        map: &'a mut HashMap<String, DomainPersonaState>,
        key: &str,
        persona_count: usize,
    ) -> &'a mut DomainPersonaState {
        if !map.contains_key(key) {
            if map.len() >= MAX_TRACKED_DOMAINS
                && let Some(evict_key) = map.keys().next().cloned()
            {
                map.remove(&evict_key);
            }
            let seed = fnv1a_64(key.as_bytes());
            map.insert(
                key.to_string(),
                DomainPersonaState::new(persona_count, seed),
            );
        }
        map.entry(key.to_string())
            .or_insert_with(|| DomainPersonaState::new(persona_count, fnv1a_64(key.as_bytes())))
    }
}

/// Process-wide sticky [`PersonaRing`] used when callers request [`ImpersonateProfile::Random`].
#[must_use]
pub fn default_persona_ring() -> &'static PersonaRing {
    static RING: OnceLock<PersonaRing> = OnceLock::new();
    RING.get_or_init(PersonaRing::new)
}

const fn family_of_profile(profile: Profile) -> Option<BrowserFamily> {
    match profile {
        Profile::Chrome147 | Profile::Chrome148 | Profile::Chrome149 => Some(BrowserFamily::Chrome),
        Profile::Edge146 | Profile::Edge147 | Profile::Edge148 => Some(BrowserFamily::Edge),
        Profile::Firefox149 | Profile::Firefox150 | Profile::Firefox151 => {
            Some(BrowserFamily::Firefox)
        }
        Profile::Safari26_2
        | Profile::Safari26_3
        | Profile::Safari26_4
        | Profile::SafariIos26
        | Profile::SafariIos26_2 => Some(BrowserFamily::Safari),
        _ => None,
    }
}

const fn is_mobile_safari(profile: Profile) -> bool {
    matches!(profile, Profile::SafariIos26 | Profile::SafariIos26_2)
}

const fn sec_ch_ua_platform(platform: Platform) -> &'static str {
    match platform {
        Platform::Windows => "\"Windows\"",
        Platform::MacOS => "\"macOS\"",
        Platform::Linux => "\"Linux\"",
        Platform::Android => "\"Android\"",
        Platform::IOS => "\"iOS\"",
        _ => "\"\"",
    }
}

const fn accept_for_family(family: BrowserFamily) -> &'static str {
    match family {
        BrowserFamily::Safari => "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        BrowserFamily::Chrome | BrowserFamily::Edge | BrowserFamily::Firefox => {
            "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8"
        }
    }
}

fn chromium_sec_ch_ua(family: BrowserFamily, major: &str) -> String {
    match family {
        BrowserFamily::Chrome => {
            format!(
                "\"Google Chrome\";v=\"{major}\", \"Chromium\";v=\"{major}\", \"Not.A/Brand\";v=\"24\""
            )
        }
        BrowserFamily::Edge => {
            format!(
                "\"Microsoft Edge\";v=\"{major}\", \"Chromium\";v=\"{major}\", \"Not.A/Brand\";v=\"24\""
            )
        }
        BrowserFamily::Firefox | BrowserFamily::Safari => String::new(),
    }
}

fn compute_sec_fetch_site(target_url: Option<&str>, referer: Option<&str>) -> &'static str {
    let Some(ref_raw) = referer.filter(|s| !s.trim().is_empty()) else {
        return "none";
    };
    let Some(target_raw) = target_url.filter(|s| !s.trim().is_empty()) else {
        return "cross-site";
    };
    let (Ok(ref_parsed), Ok(target_parsed)) =
        (url::Url::parse(ref_raw), url::Url::parse(target_raw))
    else {
        return "cross-site";
    };
    if ref_parsed.scheme() == target_parsed.scheme()
        && ref_parsed.host_str() == target_parsed.host_str()
        && ref_parsed.port_or_known_default() == target_parsed.port_or_known_default()
    {
        "same-origin"
    } else if persona_domain_key(ref_raw) == persona_domain_key(target_raw) {
        "same-site"
    } else {
        "cross-site"
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_owned_headers(hdrs: Vec<(&'static str, String)>) -> Vec<(String, String)> {
        hdrs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
    }

    #[test]
    fn maps_all_profiles() {
        assert!(to_emulation(ImpersonateProfile::Safari).is_some());
        assert!(to_emulation(ImpersonateProfile::Chrome).is_some());
        assert!(to_emulation(ImpersonateProfile::Firefox).is_some());
        assert!(to_emulation(ImpersonateProfile::Edge).is_some());
        assert!(to_emulation(ImpersonateProfile::Random).is_some());
        assert!(to_emulation(ImpersonateProfile::None).is_none());
    }

    #[test]
    fn persona_matrix_passes_coherence_self_audit() {
        assert!(PERSONA_MATRIX.len() >= 20);
        for persona in PERSONA_MATRIX {
            assert!(
                Persona::is_valid_combo(persona.profile, persona.platform),
                "invalid combo for {}",
                persona.id
            );
            let headers = to_owned_headers(persona.secondary_headers());
            let has_sec_ch = headers
                .iter()
                .any(|(k, _)| k.to_ascii_lowercase().starts_with("sec-ch-ua"));
            assert_eq!(
                has_sec_ch,
                persona.family.is_chromium(),
                "sec-ch-ua mismatch for {}",
                persona.id
            );
            assert_eq!(
                audit_persona_coherence(persona, &headers),
                Ok(()),
                "coherence audit failed for {}",
                persona.id
            );
        }
    }

    #[test]
    fn coherence_audit_catches_contradictions() {
        let ff = PERSONA_MATRIX
            .iter()
            .find(|p| p.family == BrowserFamily::Firefox)
            .unwrap();
        let bad_ff_headers = vec![
            ("user-agent".to_string(), ff.user_agent.to_string()),
            (
                "sec-ch-ua".to_string(),
                "\"Chromium\";v=\"149\"".to_string(),
            ),
        ];
        assert!(audit_persona_coherence(ff, &bad_ff_headers).is_err());

        let safari = PERSONA_MATRIX
            .iter()
            .find(|p| p.family == BrowserFamily::Safari)
            .unwrap();
        assert!(!Persona::is_valid_combo(
            Profile::Safari26_4,
            Platform::Windows
        ));
        let bad_safari = Persona {
            platform: Platform::Windows,
            ..*safari
        };
        assert!(audit_persona_coherence(&bad_safari, &[]).is_err());
    }

    #[test]
    fn contextual_sec_fetch_site_matches_navigation() {
        let chrome = persona_for_profile(ImpersonateProfile::Chrome).unwrap();
        let same_origin = chrome.contextual_headers(
            Some("https://example.com/page"),
            Some("https://example.com/home"),
        );
        assert!(
            same_origin
                .iter()
                .any(|(k, v)| *k == "sec-fetch-site" && v == "same-origin")
        );

        let same_site = chrome.contextual_headers(
            Some("https://docs.example.com/guide"),
            Some("https://www.example.com/"),
        );
        assert!(
            same_site
                .iter()
                .any(|(k, v)| *k == "sec-fetch-site" && v == "same-site")
        );

        let cross_site = chrome.contextual_headers(
            Some("https://example.com/page"),
            Some("https://www.google.com/"),
        );
        assert!(
            cross_site
                .iter()
                .any(|(k, v)| *k == "sec-fetch-site" && v == "cross-site")
        );

        let direct = chrome.contextual_headers(Some("https://example.com/page"), None);
        assert!(
            direct
                .iter()
                .any(|(k, v)| *k == "sec-fetch-site" && v == "none")
        );
    }

    #[test]
    fn domain_key_handles_subdomains_and_public_suffixes() {
        assert_eq!(
            persona_domain_key("https://api.docs.example.com/v1"),
            "example.com"
        );
        assert_eq!(
            persona_domain_key("https://shop.brand.co.uk/item"),
            "brand.co.uk"
        );
        assert_eq!(persona_domain_key("127.0.0.1"), "127.0.0.1");
        assert_eq!(persona_domain_key("localhost"), "localhost");
    }

    #[test]
    fn persona_ring_is_sticky_and_rotates_on_403_429_never_401() {
        let ring = PersonaRing::new();
        let t0 = Instant::now();
        let p1 = ring.persona_for_at("https://docs.example.com/a", t0);
        let p2 = ring.persona_for_at("https://www.example.com/b", t0);
        assert_eq!(p1.id, p2.id, "persona must remain sticky per eTLD+1");

        // 401 paywall/auth MUST never rotate or put persona into cooldown.
        assert!(!should_rotate_for_status(401));
        let rotated_401 = ring.record_outcome_at(
            "https://example.com/paywall",
            p1.id,
            401,
            Duration::from_secs(60),
            t0,
        );
        assert!(!rotated_401);
        assert!(!ring.in_cooldown_at("https://example.com", p1.id, t0));
        assert_eq!(ring.persona_for_at("https://example.com", t0).id, p1.id);

        // 403 MUST trigger cooldown and rotate.
        let rotated_403 = ring.record_outcome_at(
            "https://example.com/blocked",
            p1.id,
            403,
            Duration::from_secs(60),
            t0,
        );
        assert!(rotated_403);
        assert!(ring.in_cooldown_at("https://example.com", p1.id, t0));
        let p_after_403 = ring.persona_for_at("https://example.com", t0);
        assert_ne!(p_after_403.id, p1.id);

        // 429 MUST trigger cooldown and rotate.
        let rotated_429 = ring.record_outcome_at(
            "https://example.com/limited",
            p_after_403.id,
            429,
            Duration::from_secs(60),
            t0 + Duration::from_secs(1),
        );
        assert!(rotated_429);
        assert!(ring.in_cooldown_at(
            "https://example.com",
            p_after_403.id,
            t0 + Duration::from_secs(1)
        ));
        let p_after_429 = ring.persona_for_at("https://example.com", t0 + Duration::from_secs(1));
        assert_ne!(p_after_429.id, p_after_403.id);

        // After cooldown expires, persona is no longer marked cooling down.
        assert!(!ring.in_cooldown_at("https://example.com", p1.id, t0 + Duration::from_secs(61)));
    }
}
