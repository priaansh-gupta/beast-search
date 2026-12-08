#![forbid(unsafe_code)]
//! Browser TLS/HTTP2 impersonation profiles and realistic default headers.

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_all_profiles() {
        assert!(to_emulation(ImpersonateProfile::Safari).is_some());
        assert!(to_emulation(ImpersonateProfile::Chrome).is_some());
        assert!(to_emulation(ImpersonateProfile::Firefox).is_some());
        assert!(to_emulation(ImpersonateProfile::Edge).is_some());
        assert!(to_emulation(ImpersonateProfile::Random).is_some());
        assert!(to_emulation(ImpersonateProfile::None).is_none());
    }
}
