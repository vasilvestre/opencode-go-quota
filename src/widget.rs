//! Taskbar widget: a small transparent overlay sitting on the Windows taskbar next to the icons,
//! showing the selected quota windows at a glance (like TraySense's inline readouts).

use std::sync::Arc;

use rune::{Color, Cx, El, TextStyle, row, text};

use crate::i18n::{Lang, t};
use crate::icon::Severity;

pub const WIDGET_HEIGHT: f32 = 30.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub badge: &'static str,
    pub percent: u8,
    pub severity: Severity,
}

pub type OpenFn = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Default)]
pub struct WidgetState {
    pub entries: Vec<Entry>,
    /// Shown instead of the entries while there is no data ("…", "indisponible").
    pub placeholder: Option<String>,
    /// Whether the taskbar itself is dark, so the text keeps enough contrast.
    pub taskbar_dark: bool,
    /// Called when the pill is clicked: opens the panel and refreshes the quota.
    pub on_open: Option<OpenFn>,
    /// Interface language, for the click label and placeholder text.
    pub lang: Lang,
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: 1.0 }
}

fn base_text(dark: bool) -> Color {
    if dark { rgb(240, 240, 242) } else { rgb(30, 30, 34) }
}

fn muted_text(dark: bool) -> Color {
    if dark { rgb(175, 175, 182) } else { rgb(96, 96, 104) }
}

/// Colour of a value: near-black on a light bar, near-white on a dark bar, like the other
/// taskbar readouts. Only an alert or a reached limit switches to amber/red.
fn value_color(severity: Severity, dark: bool) -> Color {
    match (severity, dark) {
        // Normal and warning values stay neutral, like the other taskbar readouts; only a
        // reached limit (or a rate-limited window) turns red.
        (Severity::Ok | Severity::Warn, _) => base_text(dark),
        (Severity::Critical, true) => rgb(255, 69, 58),
        (Severity::Critical, false) => rgb(184, 26, 26),
    }
}

pub fn view(s: &WidgetState, _cx: &mut Cx<WidgetState>) -> El {
    let dark = s.taskbar_dark;
    // No background: the text sits straight on the taskbar, like the other readouts.
    let mut line = row()
        .key("widget-root")
        .w_full()
        .h_full()
        .items_center()
        .gap(10.0)
        .px(4.0)
        .role("button")
        .label(t(s.lang, "Ouvrir OpenCode Go", "Open OpenCode Go"))
        .on_press(|w: &mut WidgetState, _tx: &mut rune::Tx| {
            if let Some(open) = &w.on_open {
                open();
            }
        })
        .child(
            text("Go")
                .key("widget-brand")
                .font(TextStyle::new(11.5, 700.0))
                .color(muted_text(dark)),
        );

    if s.entries.is_empty() {
        let label = s.placeholder.clone().unwrap_or_else(|| "…".to_string());
        line = line.child(
            text(label)
                .key("widget-placeholder")
                .font(TextStyle::new(12.5, 600.0))
                .color(muted_text(dark)),
        );
        return line;
    }

    for entry in &s.entries {
        let color = value_color(entry.severity, dark);
        line = line.child(
            row()
                .key(format!("widget-{}", entry.badge))
                .gap(4.0)
                .items_center()
                .child(
                    text(entry.badge)
                        .font(TextStyle::new(12.0, 600.0))
                        .color(muted_text(dark)),
                )
                .child(
                    text(format!("{} %", entry.percent))
                        .font(TextStyle::new(13.5, 700.0))
                        .color(color),
                ),
        );
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn renders_entries_for_selected_windows() {
        let state = WidgetState {
            entries: vec![
                Entry { badge: "5H", percent: 13, severity: Severity::Ok },
                Entry { badge: "S", percent: 63, severity: Severity::Ok },
                Entry { badge: "M", percent: 96, severity: Severity::Critical },
            ],
            placeholder: None,
            taskbar_dark: false,
            on_open: None,
            lang: Lang::Fr,
        };
        let mut rt = Runtime::new(state, view, (260.0, WIDGET_HEIGHT), Env::new(false, 1.0));
        rt.frame(0.0);
        assert!(rt.find("widget-root").is_some());
        assert!(rt.find("widget-5H").is_some());
        assert!(rt.find("widget-S").is_some());
        assert!(rt.find("widget-M").is_some());
        assert!(rt.find("widget-placeholder").is_none());
    }

    #[test]
    fn pressing_the_pill_calls_on_open() {
        let pressed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = pressed.clone();
        let state = WidgetState {
            entries: vec![Entry { badge: "5H", percent: 13, severity: Severity::Ok }],
            placeholder: None,
            taskbar_dark: false,
            on_open: Some(Arc::new(move || {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            })),
            lang: Lang::Fr,
        };
        let mut rt = Runtime::new(state, view, (200.0, WIDGET_HEIGHT), Env::new(false, 1.0));
        rt.frame(0.0);
        let (x, y) = rt.find("widget-root").expect("root");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        for _ in 0..4 {
            rt.frame(1.0 / 60.0);
        }
        assert!(pressed.load(std::sync::atomic::Ordering::Relaxed), "clicking the pill opens the panel");
    }

    #[test]
    fn renders_placeholder_without_data() {
        let state = WidgetState {
            entries: Vec::new(),
            placeholder: Some("indisponible".into()),
            taskbar_dark: true,
            on_open: None,
            lang: Lang::En,
        };
        let mut rt = Runtime::new(state, view, (160.0, WIDGET_HEIGHT), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("widget-placeholder").is_some());
        assert!(rt.find("widget-5H").is_none());
    }

    #[test]
    fn text_colors_flip_with_the_taskbar() {
        // Normal values look like the other taskbar readouts: near-black on a light bar,
        // near-white on a dark one, with no coloured background.
        let ok_light = value_color(Severity::Ok, false);
        let ok_dark = value_color(Severity::Ok, true);
        assert!(ok_light.r < 0.2 && ok_light.g < 0.2, "dark text on a light bar");
        assert!(ok_dark.r > 0.9 && ok_dark.g > 0.9, "light text on a dark bar");
        let muted_light = muted_text(false);
        let muted_dark = muted_text(true);
        assert!(muted_light.r < 0.5 && muted_light.r > ok_light.r, "grey labels darker than the values");
        assert!(muted_dark.r > 0.6 && muted_dark.r < ok_dark.r, "grey labels lighter than the values");

        // A warning keeps the neutral ink; only a reached limit turns red, readable on both bars.
        assert_eq!(value_color(Severity::Warn, false), ok_light);
        assert_eq!(value_color(Severity::Warn, true), ok_dark);
        let crit_light = value_color(Severity::Critical, false);
        let crit_dark = value_color(Severity::Critical, true);
        assert!(crit_light.r > crit_light.g && crit_dark.r > crit_dark.g);
    }
}
