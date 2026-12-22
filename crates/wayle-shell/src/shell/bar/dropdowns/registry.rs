use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::Arc,
};

use gtk::prelude::*;
use gtk4_layer_shell::{KeyboardMode, LayerShell};
use relm4::{gtk, prelude::*};
use tracing::{debug, warn};
use wayle_config::{ClickAction, schemas::bar::Location};
use wayle_hyprland::HyprlandService;
use wayle_widgets::prelude::{BarButton, BarButtonInput};

use crate::{
    process,
    shell::{helpers::rem::rem_to_px_rounded, services::ShellServices},
};

/// CSS class mirroring `:hover`, applied to an anchor when its dropdown closes
/// while the pointer is still over it (GTK doesn't restore `:hover` after the
/// popover grab ends). Removed on the next real leave.
const HOVER_SYNC_CLASS: &str = "hover-sync";

/// Returns `value` unchanged, logging at debug if it is `None`.
///
/// Use inside dropdown factories that gate on a service dependency: instead of
/// returning `None` silently, the helper records which dropdown failed and the
/// service it was waiting on, so the dispatch-site catch-all has the cause
/// already in the log before it runs.
pub(crate) fn require_service<T>(
    dropdown: &'static str,
    service: &'static str,
    value: Option<T>,
) -> Option<T> {
    if value.is_none() {
        debug!(
            dropdown,
            service, "service unavailable, dropdown disabled on this system"
        );
    }
    value
}

/// Shared dropdown instance for a dropdown name.
///
/// Reuse keeps dropdown state consistent across modules that reference the same
/// dropdown and avoids rebuilding the same component repeatedly.
pub(crate) struct DropdownInstance {
    popover: gtk::Popover,
    _controller: Box<dyn Any>,
    thaw_target: Rc<Cell<Option<relm4::Sender<BarButtonInput>>>>,
}

impl DropdownInstance {
    pub(crate) fn new(popover: gtk::Popover, controller: Box<dyn Any>) -> Self {
        let thaw_target: Rc<Cell<Option<relm4::Sender<BarButtonInput>>>> = Rc::default();

        popover.connect_map(|popover| {
            debug!(
                width = popover.width(),
                height = popover.height(),
                autohide = popover.is_autohide(),
                classes = ?popover.css_classes(),
                "popover mapped"
            );
        });

        let thaw = thaw_target.clone();
        popover.connect_closed(move |popover| {
            debug!(
                width = popover.width(),
                height = popover.height(),
                autohide = popover.is_autohide(),
                classes = ?popover.css_classes(),
                "popover closed"
            );
            let frozen_sender = thaw.take();

            if let Some(sender) = &frozen_sender {
                sender.emit(BarButtonInput::ThawSize);
            }

            if frozen_sender.is_some()
                && let Some(parent) = popover.parent()
            {
                parent.set_size_request(-1, -1);
            }

            set_bar_keyboard_mode(popover, KeyboardMode::None);

            // Re-assert the anchor's hover look: closing here means the button
            // was just clicked, so the pointer is over it, but GTK drops its
            // `:hover` under the popover grab and won't restore it until the
            // pointer moves. `install_hover_sync_cleanup` clears the class on the
            // next real leave.
            if let Some(parent) = popover.parent() {
                parent.add_css_class(HOVER_SYNC_CLASS);
            }
        });

        Self {
            popover,
            _controller: controller,
            thaw_target,
        }
    }

    /// Toggles popover visibility for the given bar button.
    ///
    /// If the popover is already open for this button, it closes; otherwise it
    /// opens anchored to the current button. Margins are applied from the
    /// registry so individual dropdowns never handle positioning.
    fn toggle_for(&self, bar_button: &Controller<BarButton>, style: DropdownStyle) {
        let widget = bar_button.widget();
        let widget_ref = widget.upcast_ref::<gtk::Widget>();
        let visible = self.popover.is_visible();
        let same_parent = self.popover.parent().as_ref() == Some(widget_ref);

        debug!(
            visible,
            same_parent,
            has_parent = self.popover.parent().is_some(),
            classes = ?self.popover.css_classes(),
            "toggle_for"
        );

        if visible && same_parent {
            self.popover.popdown();
            return;
        }

        if visible {
            self.reparent_and_show(bar_button, style);
            return;
        }

        self.ensure_parent(widget_ref);
        self.freeze_and_show(bar_button, style);
    }

    /// Toggles popover visibility anchored to an arbitrary widget.
    ///
    /// Unlike `toggle_for`, this does not freeze/thaw a `BarButton` or lock
    /// parent size.
    fn toggle_for_widget(&self, widget: &impl IsA<gtk::Widget>, style: DropdownStyle) {
        let widget_ref = widget.upcast_ref::<gtk::Widget>();
        let same_parent = self.popover.parent().as_ref() == Some(widget_ref);

        if self.popover.is_visible() && same_parent {
            self.popover.popdown();
            return;
        }

        self.ensure_parent(widget_ref);
        self.show_for_widget(style);
    }

    fn show_for_widget(&self, style: DropdownStyle) {
        self.apply_position();
        self.apply_margins(style.margins);
        self.apply_style(&style);
        set_bar_keyboard_mode(&self.popover, KeyboardMode::OnDemand);
        debug!(
            classes = ?self.popover.css_classes(),
            autohide = self.popover.is_autohide(),
            parent_size = ?self.popover.parent().map(|p| (p.width(), p.height())),
            "popup (widget path)"
        );
        self.popover.popup();
    }

    fn reparent_and_show(&self, bar_button: &Controller<BarButton>, style: DropdownStyle) {
        if let Some(sender) = self.thaw_target.take() {
            sender.emit(BarButtonInput::ThawSize);
        }
        self.ensure_parent(bar_button.widget().upcast_ref());
        self.freeze_and_show(bar_button, style);
    }

    fn ensure_parent(&self, target: &gtk::Widget) {
        if self.popover.parent().as_ref() == Some(target) {
            return;
        }
        if self.popover.parent().is_some() {
            self.popover.unparent();
        }
        self.popover.set_parent(target);
        install_hover_sync_cleanup(target);

        let popover = self.popover.downgrade();
        target.connect_destroy(move |destroyed| {
            let Some(popover) = popover.upgrade() else {
                return;
            };
            if popover.parent().as_ref() == Some(destroyed) {
                popover.unparent();
            }
        });
    }

    fn freeze_and_show(&self, bar_button: &Controller<BarButton>, style: DropdownStyle) {
        if style.freeze_label {
            self.thaw_target.set(Some(bar_button.sender().clone()));
            bar_button.emit(BarButtonInput::FreezeSize);
            self.lock_parent_size();
        }

        self.apply_position();
        self.apply_margins(style.margins);
        self.apply_style(&style);
        set_bar_keyboard_mode(&self.popover, KeyboardMode::OnDemand);
        debug!(
            classes = ?self.popover.css_classes(),
            autohide = self.popover.is_autohide(),
            parent_size = ?self.popover.parent().map(|p| (p.width(), p.height())),
            "popup (button path)"
        );
        self.popover.popup();
    }

    fn apply_style(&self, style: &DropdownStyle) {
        self.popover.set_opacity(style.opacity);
        self.popover.set_autohide(style.autohide);
        if style.shadow_enabled {
            self.popover.add_css_class("shadow");
        } else {
            self.popover.remove_css_class("shadow");
        }
    }

    fn apply_position(&self) {
        let Some(parent) = self.popover.parent() else {
            return;
        };
        let position = Self::detect_popover_position(&parent);
        self.popover.set_position(position);

        for class in &[
            "position-top",
            "position-bottom",
            "position-left",
            "position-right",
        ] {
            self.popover.remove_css_class(class);
        }
        let class = match position {
            gtk::PositionType::Top => "position-top",
            gtk::PositionType::Bottom => "position-bottom",
            gtk::PositionType::Left => "position-left",
            gtk::PositionType::Right => "position-right",
            _ => "position-bottom",
        };
        self.popover.add_css_class(class);
    }

    fn apply_margins(&self, margins: DropdownMargins) {
        let Some(child) = self.popover.child() else {
            return;
        };
        child.set_margin_top(margins.top);
        child.set_margin_bottom(margins.bottom);
        child.set_margin_start(margins.start);
        child.set_margin_end(margins.end);
    }

    fn lock_parent_size(&self) {
        let Some(parent) = self.popover.parent() else {
            return;
        };
        parent.set_size_request(parent.width(), parent.height());
    }

    fn detect_popover_position(widget: &gtk::Widget) -> gtk::PositionType {
        let Some(window) = widget.root().and_then(|r| r.downcast::<gtk::Window>().ok()) else {
            return gtk::PositionType::Bottom;
        };

        if window.has_css_class("bottom") {
            gtk::PositionType::Top
        } else if window.has_css_class("left") {
            gtk::PositionType::Right
        } else if window.has_css_class("right") {
            gtk::PositionType::Left
        } else {
            gtk::PositionType::Bottom
        }
    }
}

impl Drop for DropdownInstance {
    fn drop(&mut self) {
        if self.popover.parent().is_some() {
            self.popover.unparent();
        }
    }
}

struct DropdownStyle {
    margins: DropdownMargins,
    opacity: f64,
    shadow_enabled: bool,
    autohide: bool,
    freeze_label: bool,
}

/// Pixel margins applied to dropdown containers.
///
/// Values are rounded to whole pixels so popover content stays visually crisp.
/// The bar-facing edge gets a smaller gap; the opposite edge and sides get
/// standard content padding.
#[derive(Debug, Clone, Copy)]
struct DropdownMargins {
    top: i32,
    bottom: i32,
    start: i32,
    end: i32,
}

impl DropdownMargins {
    const GAP_REM: f32 = 0.275;
    const CONTENT_REM: f32 = 1.0;

    fn new(scale: f32, location: Location) -> Self {
        let gap = rem_to_px_rounded(Self::GAP_REM, scale);
        let content = rem_to_px_rounded(Self::CONTENT_REM, scale);

        match location {
            Location::Top => Self {
                top: gap,
                bottom: content,
                start: content,
                end: content,
            },
            Location::Bottom => Self {
                top: content,
                bottom: gap,
                start: content,
                end: content,
            },
            Location::Left => Self {
                top: content,
                bottom: content,
                start: gap,
                end: content,
            },
            Location::Right => Self {
                top: content,
                bottom: content,
                start: content,
                end: gap,
            },
        }
    }
}

/// Factory trait for creating dropdown component instances.
pub(crate) trait DropdownFactory {
    /// Creates a dropdown component, returning `None` if required services are unavailable.
    fn create(services: &ShellServices) -> Option<DropdownInstance>;
}

/// Cache of dropdown instances keyed by dropdown name.
///
/// Dropdowns are created lazily on first use and reused afterward so repeated
/// interactions resolve to the same logical dropdown instance.
pub(crate) struct DropdownRegistry {
    services: ShellServices,
    cache: RefCell<HashMap<String, Rc<DropdownInstance>>>,
}

impl DropdownRegistry {
    pub(crate) fn new(services: &ShellServices) -> Self {
        Self {
            services: services.clone(),
            cache: RefCell::default(),
        }
    }

    /// Updates autohide on all cached dropdown popovers.
    pub(crate) fn set_all_autohide(&self, autohide: bool) {
        for instance in self.cache.borrow().values() {
            instance.popover.set_autohide(autohide);
        }
    }

    pub(crate) fn warm_all(&self) {
        for name in super::DROPDOWN_NAMES {
            let _ = self.get_or_create(name);
        }
    }

    #[allow(clippy::cognitive_complexity)]
    fn get_or_create(&self, name: &str) -> Option<Rc<DropdownInstance>> {
        let mut cache = self.cache.borrow_mut();
        if let Some(instance) = cache.get(name) {
            debug!(dropdown = name, "cache hit");
            return Some(instance.clone());
        }

        debug!(dropdown = name, "creating dropdown");
        let Some(raw) = super::create(name, &self.services) else {
            debug!(
                dropdown = name,
                "no instance created (factory declined, usually due to a missing service or dependency \
                 -- see preceding debug log from the factory for the specific cause)"
            );
            return None;
        };
        refocus_pointer_on_close(&raw.popover, self.services.hyprland.clone());
        let instance = Rc::new(raw);
        cache.insert(name.to_owned(), instance.clone());
        debug!(dropdown = name, "dropdown cached");
        Some(instance)
    }
}

/// Dispatches a click action: toggles dropdown, runs shell command, or no-ops.
pub(crate) fn dispatch_click(
    action: &ClickAction,
    registry: &DropdownRegistry,
    bar_button: &Controller<BarButton>,
) {
    dispatch_action(action, registry, |dropdown, style| {
        dropdown.toggle_for(bar_button, style);
    });
}

/// Dispatches a click action anchored to an arbitrary widget instead of a `BarButton`.
pub(crate) fn dispatch_click_widget(
    action: &ClickAction,
    registry: &DropdownRegistry,
    widget: &impl IsA<gtk::Widget>,
) {
    dispatch_action(action, registry, |dropdown, style| {
        dropdown.toggle_for_widget(widget, style);
    });
}

#[allow(clippy::cognitive_complexity)]
fn dispatch_action(
    action: &ClickAction,
    registry: &DropdownRegistry,
    toggle: impl FnOnce(&DropdownInstance, DropdownStyle),
) {
    match action {
        ClickAction::Dropdown(name) => {
            debug!(dropdown = %name, "click: dropdown");
            if let Some(dropdown) = registry.get_or_create(name) {
                let style = dropdown_style(registry);
                toggle(&dropdown, style);
            } else {
                warn!(
                    dropdown = %name,
                    "click dropped: no dropdown available (dropdown is either unregistered or its \
                     backing service is unavailable on this system)"
                );
            }
        }
        ClickAction::Shell(cmd) => {
            debug!(command = %cmd, "click: shell");
            process::run_if_set(cmd);
        }
        ClickAction::None => debug!("click: none"),
    }
}

/// Removes the [`HOVER_SYNC_CLASS`] from an anchor once the pointer really
/// leaves it.
///
/// The class is applied when a dropdown closes (in `connect_closed`) to stand
/// in for the `:hover` state GTK drops under the popover grab. Only a `Normal`
/// crossing means the pointer actually moved away — grab/ungrab crossings fire
/// while it stays put — so we clear the class solely on those. One controller
/// per anchor is enough; the popover reparents to the same anchor across opens.
fn install_hover_sync_cleanup(target: &gtk::Widget) {
    let motion = gtk::EventControllerMotion::new();
    motion.connect_leave(move |controller| {
        let is_real = controller.current_event().is_some_and(|event| {
            event
                .downcast::<gtk::gdk::CrossingEvent>()
                .is_ok_and(|crossing| crossing.mode() == gtk::gdk::CrossingMode::Normal)
        });
        if is_real && let Some(widget) = controller.widget() {
            widget.remove_css_class(HOVER_SYNC_CLASS);
        }
    });
    target.add_controller(motion);
}

/// Makes Hyprland re-evaluate pointer focus after a dropdown closes.
///
/// Autohide popovers hold an xdg_popup grab, which moves pointer focus onto the
/// popup surface. When the popup is destroyed Hyprland leaves focus there until
/// the pointer moves, so clicks on the (unmoved) button go to the dead popup and
/// are dropped. Warping the cursor onto its own position makes Hyprland refocus
/// the surface under it without visibly moving anything.
///
/// See `HYPRLAND_POPUP_FOCUS.md` in this directory for the protocol trace and
/// when this can be removed.
fn refocus_pointer_on_close(popover: &gtk::Popover, hyprland: Option<Arc<HyprlandService>>) {
    let Some(hyprland) = hyprland else {
        return;
    };
    popover.connect_closed(move |_| {
        let hyprland = hyprland.clone();
        tokio::spawn(async move {
            // Let Hyprland process the popup destroy first, or it refocuses the popup.
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            let Ok(pos) = hyprland.cursor_pos().await else {
                return;
            };
            // Hyprland >= 0.56 takes Lua dispatchers; older versions the legacy form.
            let lua = format!("hl.dsp.cursor.move({{ x = {}, y = {} }})", pos.x, pos.y);
            if hyprland
                .dispatch(&lua)
                .await
                .is_ok_and(|reply| reply.trim() == "ok")
            {
                return;
            }
            let _ = hyprland
                .dispatch(&format!("movecursor {} {}", pos.x, pos.y))
                .await;
        });
    });
}

fn set_bar_keyboard_mode(popover: &gtk::Popover, mode: KeyboardMode) {
    let Some(parent) = popover.parent() else {
        return;
    };

    let Some(window) = parent
        .root()
        .and_then(|root| root.downcast::<gtk::Window>().ok())
    else {
        return;
    };

    window.set_keyboard_mode(mode);
}

fn dropdown_style(registry: &DropdownRegistry) -> DropdownStyle {
    let config = registry.services.config.config();
    let bar = &config.bar;
    // Margins wrap dropdown content, so they use the same scale as the content.
    let scale = config.styling.scale.get().value();
    DropdownStyle {
        margins: DropdownMargins::new(scale, bar.location.get()),
        opacity: f64::from(bar.dropdown_opacity.get().value()) / 100.0,
        shadow_enabled: bar.dropdown_shadow.get(),
        autohide: bar.dropdown_autohide.get(),
        freeze_label: bar.dropdown_freeze_label.get(),
    }
}
