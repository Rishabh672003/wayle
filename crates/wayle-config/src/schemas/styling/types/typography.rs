//! Typography styling types.
//!
//! Font weight classes and system text scaling mode.

use wayle_derive::wayle_enum;

/// How Wayle sizes follow the system GTK font settings.
///
/// GTK sets the size of one CSS `rem` from `gtk-font-name` and `gtk-xft-dpi`
/// (the desktop text scaling factor). All Wayle sizes are based on `rem`.
#[wayle_enum(default)]
#[serde(rename_all = "lowercase")]
pub enum SystemTextScaling {
    /// Use the system font size and text scaling factor. One `rem` is the
    /// system font size.
    #[default]
    Follow,
    /// Ignore the system settings. One `rem` is always 16px, so only the
    /// Wayle scale options change sizes.
    Ignore,
}

/// Font weight class for typography.
///
/// Maps to CSS classes like `.weight-normal`, `.weight-bold`, etc.
/// Uses the existing `--weight-*` tokens defined in SCSS.
#[wayle_enum(default)]
#[serde(rename_all = "lowercase")]
pub enum FontWeightClass {
    /// Normal weight (--weight-normal: 400).
    #[default]
    Normal,
    /// Medium weight (--weight-medium: 500).
    Medium,
    /// Semi-bold weight (--weight-semibold: 600).
    Semibold,
    /// Bold weight (--weight-bold: 700).
    Bold,
}

impl FontWeightClass {
    /// CSS class for font weight (e.g., `weight-medium`).
    pub fn css_class(self) -> &'static str {
        match self {
            Self::Normal => "weight-normal",
            Self::Medium => "weight-medium",
            Self::Semibold => "weight-semibold",
            Self::Bold => "weight-bold",
        }
    }

    /// CSS variable name (e.g., `--weight-medium`).
    pub fn css_var(self) -> &'static str {
        match self {
            Self::Normal => "--weight-normal",
            Self::Medium => "--weight-medium",
            Self::Semibold => "--weight-semibold",
            Self::Bold => "--weight-bold",
        }
    }
}
