//! What the widget shows and how it draws: a single row of short "badge value" readouts that
//! sits straight on the taskbar with no background of its own.

use std::fmt;
use std::sync::Arc;

use rune::{Color, Cx, El, TextStyle, row, text};

/// Height of the widget band in points, matching the taskbar row it sits in.
pub const WIDGET_HEIGHT: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Ok,
    Warn,
    Critical,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Short label: "CPU", "RAM".
    pub badge: String,
    /// Already formatted: "38 %", "54°".
    pub value: String,
    pub severity: Severity,
}

pub type OnPress = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Default)]
pub struct WidgetState {
    /// Optional muted leading label ("SYS").
    pub title: Option<String>,
    pub entries: Vec<Entry>,
    /// Shown when entries is empty.
    pub placeholder: Option<String>,
    /// Whether the taskbar background is dark.
    pub dark: bool,
    /// Called when the pill is clicked.
    pub on_press: Option<OnPress>,
    /// Accessibility label for the button.
    pub press_label: Option<String>,
}

impl fmt::Debug for WidgetState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The press handler is a closure, so it has no Debug of its own; show whether one is set.
        struct Press(bool);
        impl fmt::Debug for Press {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                if self.0 {
                    f.write_str("Some(<fn>)")
                } else {
                    f.write_str("None")
                }
            }
        }
        f.debug_struct("WidgetState")
            .field("title", &self.title)
            .field("entries", &self.entries)
            .field("placeholder", &self.placeholder)
            .field("dark", &self.dark)
            .field("on_press", &Press(self.on_press.is_some()))
            .field("press_label", &self.press_label)
            .finish()
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: 1.0,
    }
}

fn base_text(dark: bool) -> Color {
    if dark {
        rgb(240, 240, 242)
    } else {
        rgb(30, 30, 34)
    }
}

fn muted_text(dark: bool) -> Color {
    if dark {
        rgb(175, 175, 182)
    } else {
        rgb(96, 96, 104)
    }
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
    let dark = s.dark;
    // No background: the text sits straight on the taskbar, like the other readouts.
    let mut line = row()
        .key("widget-root")
        .w_full()
        .h_full()
        .items_center()
        .gap(10.0)
        .px(4.0)
        .role("button")
        .on_press(|w: &mut WidgetState, _tx: &mut rune::Tx| {
            if let Some(p) = &w.on_press {
                p();
            }
        });
    if let Some(label) = &s.press_label {
        line = line.label(label.clone());
    }
    if let Some(title) = &s.title {
        line = line.child(
            text(title.clone())
                .key("widget-title")
                .font(TextStyle::new(11.5, 700.0))
                .color(muted_text(dark)),
        );
    }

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
                    text(entry.badge.clone())
                        .font(TextStyle::new(12.0, 600.0))
                        .color(muted_text(dark)),
                )
                .child(
                    text(entry.value.clone())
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
    fn renders_entries() {
        let state = WidgetState {
            title: None,
            entries: vec![
                Entry {
                    badge: "CPU".into(),
                    value: "13 %".into(),
                    severity: Severity::Ok,
                },
                Entry {
                    badge: "RAM".into(),
                    value: "63 %".into(),
                    severity: Severity::Ok,
                },
                Entry {
                    badge: "SSD".into(),
                    value: "96 %".into(),
                    severity: Severity::Critical,
                },
            ],
            placeholder: None,
            dark: false,
            on_press: None,
            press_label: None,
        };
        let mut rt = Runtime::new(state, view, (260.0, WIDGET_HEIGHT), Env::new(false, 1.0));
        rt.frame(0.0);
        assert!(rt.find("widget-root").is_some());
        assert!(rt.find("widget-CPU").is_some());
        assert!(rt.find("widget-RAM").is_some());
        assert!(rt.find("widget-SSD").is_some());
        assert!(rt.find("widget-placeholder").is_none());
        assert!(rt.find("widget-title").is_none());
    }

    #[test]
    fn pressing_the_pill_calls_on_press() {
        let pressed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = pressed.clone();
        let state = WidgetState {
            title: None,
            entries: vec![Entry {
                badge: "CPU".into(),
                value: "13 %".into(),
                severity: Severity::Ok,
            }],
            placeholder: None,
            dark: false,
            on_press: Some(Arc::new(move || {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            })),
            press_label: None,
        };
        let mut rt = Runtime::new(state, view, (200.0, WIDGET_HEIGHT), Env::new(false, 1.0));
        rt.frame(0.0);
        let (x, y) = rt.find("widget-root").expect("root");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        for _ in 0..4 {
            rt.frame(1.0 / 60.0);
        }
        assert!(
            pressed.load(std::sync::atomic::Ordering::Relaxed),
            "clicking the pill opens the panel"
        );
    }

    #[test]
    fn renders_placeholder_without_data() {
        let state = WidgetState {
            title: None,
            entries: Vec::new(),
            placeholder: Some("indisponible".into()),
            dark: true,
            on_press: None,
            press_label: None,
        };
        let mut rt = Runtime::new(state, view, (160.0, WIDGET_HEIGHT), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("widget-placeholder").is_some());
        assert!(rt.find("widget-CPU").is_none());
    }

    #[test]
    fn renders_title_when_set() {
        let state = WidgetState {
            title: Some("SYS".into()),
            entries: vec![Entry {
                badge: "CPU".into(),
                value: "13 %".into(),
                severity: Severity::Ok,
            }],
            ..WidgetState::default()
        };
        let mut rt = Runtime::new(state, view, (260.0, WIDGET_HEIGHT), Env::new(false, 1.0));
        rt.frame(0.0);
        assert!(rt.find("widget-title").is_some());

        let mut rt = Runtime::new(
            WidgetState::default(),
            view,
            (260.0, WIDGET_HEIGHT),
            Env::new(false, 1.0),
        );
        rt.frame(0.0);
        assert!(rt.find("widget-title").is_none());
    }

    #[test]
    fn text_colors_flip_with_the_taskbar() {
        // Normal values look like the other taskbar readouts: near-black on a light bar,
        // near-white on a dark one, with no coloured background.
        let ok_light = value_color(Severity::Ok, false);
        let ok_dark = value_color(Severity::Ok, true);
        assert!(
            ok_light.r < 0.2 && ok_light.g < 0.2,
            "dark text on a light bar"
        );
        assert!(
            ok_dark.r > 0.9 && ok_dark.g > 0.9,
            "light text on a dark bar"
        );
        let muted_light = muted_text(false);
        let muted_dark = muted_text(true);
        assert!(
            muted_light.r < 0.5 && muted_light.r > ok_light.r,
            "grey labels darker than the values"
        );
        assert!(
            muted_dark.r > 0.6 && muted_dark.r < ok_dark.r,
            "grey labels lighter than the values"
        );

        // A warning keeps the neutral ink; only a reached limit turns red, readable on both bars.
        assert_eq!(value_color(Severity::Warn, false), ok_light);
        assert_eq!(value_color(Severity::Warn, true), ok_dark);
        let crit_light = value_color(Severity::Critical, false);
        let crit_dark = value_color(Severity::Critical, true);
        assert!(crit_light.r > crit_light.g && crit_dark.r > crit_dark.g);
    }
}
