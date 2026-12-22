use glib::{Propagation, object::IsA};
use gtk4::{
    EventControllerScroll, EventControllerScrollFlags, GestureClick, Widget,
    prelude::{EventControllerExt, GestureSingleExt, WidgetExt},
};
use relm4::Sender;
use tracing::debug;

use super::types::BarButtonOutput;

/// Joins the lines of a label with single spaces. A bar label is one line,
/// but text from other programs (for example a stream title) can contain
/// line breaks.
pub(super) fn single_line(label: String) -> String {
    let is_break = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    if !label.contains(is_break) {
        return label;
    }

    label
        .split(is_break)
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn attach_click_gesture(widget: &impl IsA<Widget>, sender: Sender<BarButtonOutput>) {
    let click = GestureClick::new();
    click.set_button(0);

    click.connect_pressed(move |gesture, _n_press, _x, _y| {
        let button = gesture.current_button();
        let event = match button {
            1 => BarButtonOutput::LeftClick,
            2 => BarButtonOutput::MiddleClick,
            3 => BarButtonOutput::RightClick,
            _ => return,
        };
        debug!(
            button,
            classes = ?gesture.widget().map(|widget| widget.css_classes()),
            "bar button click"
        );
        let _ = sender.send(event);
    });

    widget.add_controller(click);
}

pub(super) fn attach_scroll_controller(
    widget: &impl IsA<Widget>,
    sender: Sender<BarButtonOutput>,
    sensitivity: f64,
) {
    let scroll = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
    let threshold = 0.5 / sensitivity.max(0.1);

    scroll.connect_scroll(move |controller, _dx, dy| {
        if dy.abs() < threshold {
            return Propagation::Proceed;
        }
        let event = if dy < 0.0 {
            BarButtonOutput::ScrollUp
        } else {
            BarButtonOutput::ScrollDown
        };
        debug!(
            dy,
            classes = ?controller.widget().map(|widget| widget.css_classes()),
            "bar button scroll"
        );
        let _ = sender.send(event);
        Propagation::Stop
    });

    widget.add_controller(scroll);
}

pub(super) fn setup_event_controllers(
    widget: &impl IsA<Widget>,
    sender: Sender<BarButtonOutput>,
    scroll_sensitivity: f64,
) {
    attach_click_gesture(widget, sender.clone());
    attach_scroll_controller(widget, sender, scroll_sensitivity);
}

#[cfg(test)]
mod tests {
    use super::single_line;

    #[test]
    fn single_line_joins_lines_with_spaces() {
        let title = String::from("tri - xQc gets upset \nAND it actually went well\r\n");
        assert_eq!(single_line(title), "tri - xQc gets upset AND it actually went well");
    }

    #[test]
    fn single_line_keeps_text_without_breaks() {
        assert_eq!(single_line(String::from("  Artist - Song ")), "  Artist - Song ");
    }
}
