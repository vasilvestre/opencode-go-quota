//! Host side of the widget: the overlay handle, the options, and the keeper thread that keeps
//! the widget above Explorer's taskbar and in sync with the taskbar background colour.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rune::{
    ContentSizing, DisplayTarget, OverlayHandle, OverlayLevel, OverlayOptions, OverlayPlacement,
    OverlaySpec,
};

use crate::model::{WIDGET_HEIGHT, WidgetState, view};
use crate::place::{DisplayGeometry, avoid_overlaps, widget_origin};
use crate::win;

#[derive(Debug, Clone)]
pub struct TaskbarOptions {
    /// Window title and the name `find_own_window` uses to find our window.
    pub name: &'static str,
    pub height: f32,
    pub width: f32,
    pub max_width: f32,
    pub interactive: bool,
    pub level: OverlayLevel,
    pub prewarm: bool,
    pub refresh_ms: u64,
}

impl Default for TaskbarOptions {
    fn default() -> Self {
        TaskbarOptions {
            name: "taskbar-widget",
            height: WIDGET_HEIGHT,
            width: 180.0,
            max_width: 470.0,
            interactive: true,
            level: OverlayLevel::AboveStatus,
            // The overlay starts hidden; preparing it on first show keeps launch free of GPU prewarm.
            prewarm: false,
            refresh_ms: 700,
        }
    }
}

/// State shared between the UI thread and the keeper thread.
struct Shared {
    enabled: bool,
    /// Physical rect of the display that holds the widget: (x, y, width, height).
    display: Option<(i32, i32, i32, i32)>,
    /// Screen rect sampled for the taskbar background colour, in physical pixels.
    sample: Option<(i32, i32, i32, i32)>,
    /// Whether the sampled taskbar background is dark.
    dark: bool,
    /// Where the last `present` put the widget, in display-local points.
    origin: Option<(f32, f32)>,
}

#[derive(Clone)]
pub struct TaskbarWidget {
    handle: OverlayHandle<WidgetState>,
    shared: Arc<Mutex<Shared>>,
    options: TaskbarOptions,
}

impl TaskbarWidget {
    /// Adds the hidden overlay to `app` and starts the keeper thread.
    pub fn install<S: 'static>(app: &mut rune::App<S>, options: TaskbarOptions) -> TaskbarWidget {
        let spec = OverlaySpec::new(options.name, (options.width, options.height), view)
            .interactive(options.interactive)
            .sizing(ContentSizing::FitWidth)
            .max_size((options.max_width, options.height))
            // Text-only widget: the CPU painter avoids creating a GPU device at idle.
            .renderer(rune::RendererKind::Cpu)
            .options(OverlayOptions {
                placement: Some(OverlayPlacement::Rect {
                    x: 12.0,
                    y: 0.0,
                    width: options.width,
                    height: options.height,
                }),
                display: DisplayTarget::Primary,
                level: options.level,
                prewarm: options.prewarm,
                ..Default::default()
            });
        let handle = app.overlay(spec, WidgetState::default());
        handle.hide();
        let shared = Arc::new(Mutex::new(Shared {
            enabled: false,
            display: None,
            sample: None,
            dark: false,
            origin: None,
        }));
        spawn_keeper(
            handle.clone(),
            shared.clone(),
            options.name,
            options.refresh_ms,
        );
        TaskbarWidget {
            handle,
            shared,
            options,
        }
    }

    /// Turns the widget on or off. Turning it off hides it right away.
    pub fn set_enabled(&self, enabled: bool) {
        let hide = {
            let mut shared = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            shared.enabled = enabled;
            !enabled
        };
        if hide {
            self.handle.hide();
        }
    }

    pub fn enabled(&self) -> bool {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .enabled
    }

    /// Where the last `present` placed the widget, in display-local points. `None` before the
    /// first `present` and while the widget is disabled.
    pub fn last_origin(&self) -> Option<(f32, f32)> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).origin
    }

    /// Places the widget on `display`, updates its content and shows or hides it according to
    /// whether the taskbar is on screen.
    pub fn present(&self, display: &DisplayGeometry, offset_x: f32, mut state: WidgetState) {
        let (mut x, y) = widget_origin(display, self.options.height, offset_x);
        let target = match &display.native {
            Some(id) => DisplayTarget::Native(*id),
            None => DisplayTarget::Primary,
        };
        let scale = display.scale;
        let display_rect = (
            display.pos_x.round() as i32,
            display.pos_y.round() as i32,
            display.size_w.round() as i32,
            display.size_h.round() as i32,
        );
        let vertical_taskbar =
            display.work_x > display.pos_x + 4.0 && display.work_w < display.size_w - 4.0;
        if !vertical_taskbar {
            // Keep clear of other programs' taskbar widgets.
            let band_top = (display.pos_y + y as f64 * scale).round() as i32;
            let band_bottom = band_top + (self.options.height as f64 * scale).round() as i32;
            let occupied = win::foreign_taskbar_intervals(display_rect, (band_top, band_bottom));
            if !occupied.is_empty() {
                let desired = display.pos_x + x as f64 * scale;
                let width = self.options.width as f64 * scale;
                let placed = avoid_overlaps(desired, width, &occupied, 8.0 * scale);
                x = ((placed - display.pos_x) / scale) as f32;
            }
        }
        // Sample the area the pill covers. The pill itself is tinted like the palette, so the
        // measured value stays consistent with the text drawn on top of it.
        let sample = (
            (display.pos_x + (x as f64 + 6.0) * scale).round() as i32,
            (display.pos_y + (y as f64 + 4.0) * scale).round() as i32,
            (200.0 * scale).round() as i32,
            ((self.options.height as f64 - 8.0) * scale).round() as i32,
        );
        let visible = win::visible_on(Some(display_rect));
        // Shared state changes under the lock, but Rune and Win32 calls run without it:
        // raising our window is synchronous to the UI thread, which takes this same lock.
        let (enabled, dark) = {
            let mut shared = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            if !shared.enabled {
                (false, false)
            } else {
                shared.display = Some(display_rect);
                shared.sample = Some(sample);
                shared.origin = Some((x, y));
                if visible
                    && let Some(dark) = win::region_is_dark(sample.0, sample.1, sample.2, sample.3)
                        .or_else(rune::tray::taskbar_dark)
                {
                    shared.dark = dark;
                }
                (true, shared.dark)
            }
        };
        if !enabled {
            self.handle.hide();
            return;
        }
        self.handle.set_display(target);
        self.handle.set_placement(Some(OverlayPlacement::Rect {
            x,
            y,
            width: self.options.width,
            height: self.options.height,
        }));
        state.dark = dark;
        self.handle.update(move |w, _| *w = state);
        if visible {
            self.handle.show();
            if let Some(hwnd) = win::find_own_window(self.options.name) {
                win::raise_topmost(hwnd);
            }
        } else {
            self.handle.hide();
        }
    }

    pub fn hide(&self) {
        self.handle.hide();
    }
}

/// Keeps the widget above the taskbar. Explorer re-asserts its own topmost z-order when the
/// taskbar is re-shown (after a fullscreen app, an Explorer restart, a click on the taskbar),
/// which buries a topmost overlay until it is raised again. This also hides the widget while the
/// taskbar is hidden or covered by a fullscreen app on its display, and re-reads the taskbar
/// background colour so the text keeps its contrast.
fn spawn_keeper(
    handle: OverlayHandle<WidgetState>,
    shared: Arc<Mutex<Shared>>,
    name: &'static str,
    refresh_ms: u64,
) {
    let _ = std::thread::Builder::new()
        .name("anytaskbar-keeper".into())
        .spawn(move || {
            let mut widget_hwnd: Option<isize> = None;
            loop {
                std::thread::sleep(Duration::from_millis(refresh_ms));
                // Decide under the lock, then act outside it: `raise_topmost` sends a message to the
                // UI thread, which takes this same lock in `present`, so holding it would deadlock.
                let plan = {
                    let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
                    if !state.enabled {
                        None
                    } else {
                        let visible = win::visible_on(state.display);
                        let dark_update = if visible
                            && let Some(sample) = state.sample
                            && let Some(dark) =
                                win::region_is_dark(sample.0, sample.1, sample.2, sample.3)
                            && state.dark != dark
                        {
                            state.dark = dark;
                            Some(dark)
                        } else {
                            None
                        };
                        Some((visible, dark_update))
                    }
                };
                let Some((visible, dark_update)) = plan else {
                    continue;
                };
                if let Some(dark) = dark_update {
                    handle.update(move |w, _| w.dark = dark);
                }
                if !visible {
                    handle.hide();
                    continue;
                }
                handle.show();
                // Rune's show() is a no-op while the overlay is already visible, so Explorer's
                // taskbar can end up above it (notably on secondary taskbars). Re-raise ourselves.
                let found = match widget_hwnd {
                    Some(hwnd) if win::raise_topmost(hwnd) => Some(hwnd),
                    _ => win::find_own_window(name).filter(|&hwnd| win::raise_topmost(hwnd)),
                };
                widget_hwnd = found;
            }
        });
}
