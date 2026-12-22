//! Base sizes (in `rem`) for bar content. All bar text and icon sizes start here.
//!
//! The final size is `base * bar.scale * bar.<text|icon>-scale * <module scale>`,
//! converted to whole px with the real `rem` size.

/// Bar button icon. Larger than module icons because it sits in a padded container.
pub(crate) const BUTTON_ICON_REM: f32 = 1.6;

/// Icons drawn inline in the bar: workspace app icons and systray icons.
pub(crate) const MODULE_ICON_REM: f32 = 1.3;

/// All bar text: button labels and workspace labels.
pub(crate) const LABEL_REM: f32 = 1.04;

/// Padding around bar button icons and labels.
pub(crate) const BUTTON_PADDING_REM: f32 = 0.5;

/// Gap between bar button icon and label.
pub(crate) const BUTTON_GAP_REM: f32 = 0.5;
