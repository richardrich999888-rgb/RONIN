//! Protocol version negotiation.
//!
//! VCP uses a version handshake at the beginning of every connection.
//! Both sides announce their supported versions and agree on the
//! highest mutually supported version.

use crate::errors::WireError;
use serde::{Deserialize, Serialize};

/// Current protocol version.
pub const CURRENT_VERSION: u16 = 0x0002;

/// Minimum supported protocol version.
pub const MIN_VERSION: u16 = 0x0002;

/// Maximum supported protocol version.
pub const MAX_VERSION: u16 = 0x0002;

/// Version handshake message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VersionHandshake {
    /// Supported protocol versions (ordered highest to lowest).
    pub supported_versions: Vec<u16>,
    /// Implementation name.
    pub implementation: String,
    /// Implementation version string.
    pub impl_version: String,
}

impl VersionHandshake {
    /// Create a handshake for the current implementation.
    pub fn new() -> Self {
        Self {
            supported_versions: vec![CURRENT_VERSION],
            implementation: "vcp-core".to_string(),
            impl_version: "0.2.0".to_string(),
        }
    }
}

impl Default for VersionHandshake {
    fn default() -> Self {
        Self::new()
    }
}

/// Negotiate the protocol version between local and remote handshakes.
///
/// Returns the highest mutually supported version.
///
/// # Errors
///
/// Returns `Err(VersionNegotiationFailed)` if there is no common version.
pub fn negotiate_version(
    local: &VersionHandshake,
    remote: &VersionHandshake,
) -> Result<u16, WireError> {
    // Find highest common version
    let mut best: Option<u16> = None;
    for &lv in &local.supported_versions {
        if remote.supported_versions.contains(&lv) {
            match best {
                Some(current) if lv > current => best = Some(lv),
                None => best = Some(lv),
                _ => {}
            }
        }
    }

    best.ok_or_else(|| WireError::VersionNegotiationFailed {
        local: local.supported_versions.clone(),
        remote: remote.supported_versions.clone(),
    })
}

/// Check if a version is supported by this implementation.
pub fn is_version_supported(version: u16) -> bool {
    version >= MIN_VERSION && version <= MAX_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negotiate_both_v2() {
        let local = VersionHandshake::new();
        let remote = VersionHandshake::new();
        let version = negotiate_version(&local, &remote).unwrap();
        assert_eq!(version, CURRENT_VERSION);
    }

    #[test]
    fn negotiate_no_overlap() {
        let local = VersionHandshake {
            supported_versions: vec![0x0002],
            implementation: "test".to_string(),
            impl_version: "1.0".to_string(),
        };
        let remote = VersionHandshake {
            supported_versions: vec![0x0003],
            implementation: "other".to_string(),
            impl_version: "2.0".to_string(),
        };
        let result = negotiate_version(&local, &remote);
        assert!(matches!(
            result,
            Err(WireError::VersionNegotiationFailed { .. })
        ));
    }

    #[test]
    fn negotiate_highest_common() {
        let local = VersionHandshake {
            supported_versions: vec![0x0002, 0x0003, 0x0004],
            implementation: "test".to_string(),
            impl_version: "1.0".to_string(),
        };
        let remote = VersionHandshake {
            supported_versions: vec![0x0001, 0x0002, 0x0003],
            implementation: "other".to_string(),
            impl_version: "2.0".to_string(),
        };
        let version = negotiate_version(&local, &remote).unwrap();
        assert_eq!(version, 0x0003);
    }

    #[test]
    fn is_version_supported_current() {
        assert!(is_version_supported(CURRENT_VERSION));
    }

    #[test]
    fn is_version_supported_old() {
        assert!(!is_version_supported(0x0001));
    }

    #[test]
    fn is_version_supported_future() {
        assert!(!is_version_supported(0x0099));
    }

    #[test]
    fn default_handshake() {
        let hs = VersionHandshake::default();
        assert_eq!(hs.supported_versions, vec![CURRENT_VERSION]);
        assert_eq!(hs.implementation, "vcp-core");
    }

    #[test]
    fn negotiate_empty_local() {
        let local = VersionHandshake {
            supported_versions: vec![],
            implementation: "test".to_string(),
            impl_version: "1.0".to_string(),
        };
        let remote = VersionHandshake::new();
        let result = negotiate_version(&local, &remote);
        assert!(matches!(
            result,
            Err(WireError::VersionNegotiationFailed { .. })
        ));
    }
}
