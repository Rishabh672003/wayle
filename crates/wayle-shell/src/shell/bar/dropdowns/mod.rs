mod audio;
mod battery;
mod bluetooth;
mod brightness;
mod calendar;
mod dashboard;
mod media;
mod network;
mod notification;
mod registry;
mod weather;

pub(crate) use self::{
    battery::format_time_remaining,
    registry::{
        DropdownFactory, DropdownInstance, DropdownRegistry, dispatch_click, dispatch_click_widget,
        require_service,
    },
};
use crate::shell::{helpers::rem::rem_factor, services::ShellServices};

/// Scales a base px size (designed for a 16px `rem`) by `scale` and the real `rem` size,
/// so the dropdown box grows with its `rem`-sized content.
pub(crate) fn scaled_dimension(base: f32, scale: f32) -> i32 {
    (base * scale * rem_factor()).round() as i32
}

macro_rules! register_dropdowns {
    ($($name:literal => $factory:ty),+ $(,)?) => {
        pub(crate) const DROPDOWN_NAMES: &[&str] = &[$($name),+];

        pub(crate) fn create(
            name: &str,
            services: &ShellServices,
        ) -> Option<DropdownInstance> {
            match name {
                $($name => <$factory as DropdownFactory>::create(services),)+
                _ => {
                    tracing::warn!(dropdown = name, "unknown dropdown type");
                    None
                }
            }
        }
    };
}

register_dropdowns! {
    "audio" => audio::Factory,
    "battery" => battery::Factory,
    "bluetooth" => bluetooth::Factory,
    "brightness" => brightness::Factory,
    "calendar" => calendar::Factory,
    "dashboard" => dashboard::Factory,
    "media" => media::Factory,
    "network" => network::Factory,
    "notification" => notification::Factory,
    "weather" => weather::Factory,
}
