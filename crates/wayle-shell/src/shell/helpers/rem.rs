//! Real size of one CSS `rem` in px.
//!
//! GTK sets one `rem` from `gtk-font-name` and `gtk-xft-dpi`: font size in pt
//! multiplied by dpi / 72. CSS sizes in `rem` follow these settings. Rust code
//! that converts `rem` to px must use the same value. Use [`rem_to_px_rounded`]
//! for this, and watch [`rem_changes`] to update when the value changes.

use std::sync::LazyLock;

use futures::{Stream, StreamExt};
use gtk4::pango;
use tokio::sync::mpsc;
use tracing::debug;
use wayle_config::{ConfigProperty, schemas::styling::SystemTextScaling};
use wayle_core::Property;

/// Size of one `rem` in px when GTK uses a 12pt font at 96 dpi.
pub(crate) const DEFAULT_REM_PX: f32 = 16.0;

const DEFAULT_DPI: f32 = 96.0;
const PINNED_FONT_PT: i32 = 12;

static REM_PX: LazyLock<Property<f32>> = LazyLock::new(|| Property::new(DEFAULT_REM_PX));

/// Current size of one `rem` in px.
pub(crate) fn rem_px() -> f32 {
    REM_PX.get()
}

/// Ratio of the current `rem` to [`DEFAULT_REM_PX`]. Multiply fixed px sizes by it.
pub(crate) fn rem_factor() -> f32 {
    rem_px() / DEFAULT_REM_PX
}

/// Converts `rem * scale` to whole px.
///
/// GTK4 makes icons blurry when they are not on whole pixel boundaries, so
/// the result is rounded.
pub(crate) fn rem_to_px_rounded(rem: f32, scale: f32) -> i32 {
    (rem * scale * rem_px()).round() as i32
}

/// Stream of `rem` sizes. Yields the current value first.
pub(crate) fn rem_changes() -> impl Stream<Item = f32> + Send + 'static {
    REM_PX.watch()
}

/// Sends `()` to `tx` each time the `rem` size changes (not for the current value).
pub(crate) fn subscribe_rem_changes(tx: mpsc::UnboundedSender<()>) {
    let mut stream = Box::pin(rem_changes().skip(1));
    tokio::spawn(async move {
        while stream.next().await.is_some() {
            if tx.send(()).is_err() {
                break;
            }
        }
    });
}

/// Applies the system text scaling mode and keeps the `rem` size current.
///
/// Call once on the GTK main thread before widgets are built.
pub(crate) fn init(mode: &ConfigProperty<SystemTextScaling>) {
    let Some(settings) = gtk4::Settings::default() else {
        debug!("no GTK settings; rem stays at default");
        return;
    };

    apply_mode(&settings, mode.get());

    settings.connect_gtk_font_name_notify(|settings| REM_PX.set(compute_rem_px(settings)));
    settings.connect_gtk_xft_dpi_notify(|settings| REM_PX.set(compute_rem_px(settings)));

    let mut stream = Box::pin(mode.watch().skip(1));
    relm4::spawn_local(async move {
        while let Some(mode) = stream.next().await {
            apply_mode(&settings, mode);
        }
    });
}

fn apply_mode(settings: &gtk4::Settings, mode: SystemTextScaling) {
    match mode {
        SystemTextScaling::Follow => {
            settings.reset_property("gtk-xft-dpi");
            settings.reset_property("gtk-font-name");
        }
        SystemTextScaling::Ignore => {
            settings.reset_property("gtk-font-name");
            let mut font = settings
                .gtk_font_name()
                .map(|name| pango::FontDescription::from_string(&name))
                .unwrap_or_default();
            font.set_size(PINNED_FONT_PT * pango::SCALE);
            settings.set_gtk_font_name(Some(&font.to_string()));
            settings.set_gtk_xft_dpi((DEFAULT_DPI * 1024.0) as i32);
        }
    }

    REM_PX.set(compute_rem_px(settings));
    debug!(?mode, rem_px = rem_px(), "system text scaling applied");
}

fn compute_rem_px(settings: &gtk4::Settings) -> f32 {
    let Some(name) = settings.gtk_font_name() else {
        return DEFAULT_REM_PX;
    };

    let font = pango::FontDescription::from_string(&name);
    let size = font.size() as f32 / pango::SCALE as f32;
    if size <= 0.0 {
        return DEFAULT_REM_PX;
    }
    if font.is_size_absolute() {
        return size;
    }

    let dpi = settings.gtk_xft_dpi();
    let dpi = if dpi > 0 { dpi as f32 / 1024.0 } else { DEFAULT_DPI };
    size * dpi / 72.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_with_current_rem() {
        REM_PX.set(18.08);
        assert_eq!(rem_to_px_rounded(1.3, 1.0), 24);
        REM_PX.set(DEFAULT_REM_PX);
        assert_eq!(rem_to_px_rounded(1.3, 1.0), 21);
        assert!((rem_factor() - 1.0).abs() < f32::EPSILON);
    }
}
