# anytaskbar

Taskbar widget host for Windows, built on the [Rune](https://github.com/anomalyco/rune) UI framework. It puts a small transparent overlay in the taskbar band and keeps it there.

## What it does

- Shows one row of short readouts, or a placeholder while there is no data.
- Takes clicks when the widget is interactive, and passes them through to the taskbar otherwise.
- Tracks the taskbar: the widget hides while the taskbar is hidden or covered by a fullscreen app.
- Samples the taskbar background and flips the text between light and dark so it stays readable.
- Re-raises itself above Explorer's taskbar every `refresh_ms`, because Explorer re-asserts its own topmost order.
- Optionally draws a muted leading title, for example `Go`, before the readouts.

## Usage

Create the widget after `App::new` and before `App::run`:

```rust
use anytaskbar::{DisplayGeometry, Entry, Severity, TaskbarOptions, TaskbarWidget, WidgetState};

let mut app = App::new(/* your spec */);
let widget = TaskbarWidget::install(&mut app, TaskbarOptions::default());
widget.set_enabled(true);

let geometry = DisplayGeometry {
    pos_x: 0.0,
    pos_y: 0.0,
    size_w: 1920.0,
    size_h: 1080.0,
    work_x: 0.0,
    work_y: 0.0,
    work_w: 1920.0,
    work_h: 1032.0,
    scale: 1.0,
    native: None,
};

widget.present(
    &geometry,
    12.0,
    WidgetState {
        title: Some("Go".to_string()),
        entries: vec![Entry {
            badge: "5H".to_string(),
            value: "38 %".to_string(),
            severity: Severity::Ok,
        }],
        ..WidgetState::default()
    },
);
```

`set_enabled(false)` hides the widget. `hide()` hides it without changing the enabled flag. The next `present` call shows it again when the taskbar is on screen.

## Public API

- `TaskbarOptions`: window name, size, interactivity, overlay level and refresh period. `Default` uses the name `taskbar-widget`, a height of 30 points and a refresh every 700 ms.
- `TaskbarWidget`: `install`, `set_enabled`, `enabled`, `present`, `hide`.
- `WidgetState`: title, entries, placeholder, dark flag, click handler and accessibility label.
- `Entry`: badge, formatted value and `Severity` (`Ok`, `Warn`, `Critical`).
- `WIDGET_HEIGHT`: the widget height in points.
- `view`: the Rune view function, for tests and custom specs.
- `DisplayGeometry` and `widget_origin`: where the widget sits in the taskbar band.
- `debug_probe`: prints what the taskbar visibility check sees.

## Windows only

The widget targets the Windows taskbar. The Win32 helpers compile on every platform. Off Windows, `visible_on` returns `true`, `region_is_dark` returns `None`, and `find_own_window` and `raise_topmost` do nothing.

Next:

```bash
cd anytaskbar
cargo test
```
