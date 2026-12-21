//! Taskbar widget for Windows: a small transparent Rune overlay that sits in the taskbar band
//! next to the notification area. It shows a few short readouts, reacts to clicks when
//! interactive, tracks whether the taskbar is on screen, adapts its text contrast to a light or
//! dark taskbar, and keeps itself above Explorer.

pub use rune;

mod host;
mod model;
mod place;
mod win;

pub use host::{TaskbarOptions, TaskbarWidget};
pub use model::{Entry, OnPress, Severity, WIDGET_HEIGHT, WidgetState, view};
pub use place::{DisplayGeometry, widget_origin};
pub use win::debug_probe;
