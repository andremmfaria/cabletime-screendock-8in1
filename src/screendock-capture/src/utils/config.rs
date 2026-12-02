//! Configuration sections the capture crate reads. The aggregate file and its loading belong to
//! the program that owns the config file.

pub use super::types::{
    CaptureBackendChoice, CaptureConfig, DisplayMode, FallbackPolicy, Placement,
    VirtualDisplayConfig, WaylandBackend,
};

// Virtual monitor settings: the impls of the types only the daemon reads.

impl DisplayMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mirror => "mirror",
            Self::Extend => "extend",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "mirror" => Some(Self::Mirror),
            "extend" => Some(Self::Extend),
            _ => None,
        }
    }
}

impl Placement {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RightOf => "right-of",
            Self::LeftOf => "left-of",
            Self::Above => "above",
            Self::Below => "below",
            Self::At => "at",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "right-of" => Self::RightOf,
            "left-of" => Self::LeftOf,
            "above" => Self::Above,
            "below" => Self::Below,
            "at" => Self::At,
            _ => return None,
        })
    }
}

impl WaylandBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Mutter => "mutter",
            Self::Portal => "portal",
            Self::Wlroots => "wlroots",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "auto" => Self::Auto,
            "mutter" => Self::Mutter,
            "portal" => Self::Portal,
            "wlroots" => Self::Wlroots,
            _ => return None,
        })
    }
}
