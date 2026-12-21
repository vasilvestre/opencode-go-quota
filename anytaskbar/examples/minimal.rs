//! Minimal taskbar widget: install one pill with three dummy readouts, then run the app.

use anytaskbar::rune;
use anytaskbar::{DisplayGeometry, Entry, Severity, TaskbarOptions, TaskbarWidget, WidgetState};

fn init() {}

fn view(_state: &(), _cx: &mut rune::Cx<()>) -> rune::El {
    rune::text("anytaskbar minimal example")
}

/// Builds the geometry the widget host expects from the first connected display.
fn first_display() -> Option<DisplayGeometry> {
    let d = rune::displays().into_iter().next()?;
    let ((work_x, work_y), (work_w, work_h)) = d.work_area();
    Some(DisplayGeometry {
        pos_x: d.position.0 as f64,
        pos_y: d.position.1 as f64,
        size_w: d.size.0 as f64,
        size_h: d.size.1 as f64,
        work_x: work_x as f64,
        work_y: work_y as f64,
        work_w: work_w as f64,
        work_h: work_h as f64,
        scale: d.scale.max(0.5),
        native: d.native_id(),
    })
}

fn main() {
    let mut app = rune::App::new(rune::AppSpec::new(
        "anytaskbar example",
        (320.0, 120.0),
        init,
        view,
    ));
    let widget = TaskbarWidget::install(&mut app, TaskbarOptions::default());
    widget.set_enabled(true);
    if let Some(geometry) = first_display() {
        let state = WidgetState {
            title: Some("SYS".to_string()),
            entries: vec![
                Entry {
                    badge: "CPU".to_string(),
                    value: "12 %".to_string(),
                    severity: Severity::Ok,
                },
                Entry {
                    badge: "RAM".to_string(),
                    value: "61 %".to_string(),
                    severity: Severity::Warn,
                },
                Entry {
                    badge: "SSD".to_string(),
                    value: "94 %".to_string(),
                    severity: Severity::Critical,
                },
            ],
            press_label: Some("Example taskbar widget".to_string()),
            ..WidgetState::default()
        };
        widget.present(&geometry, 12.0, state);
    }
    app.run();
}
