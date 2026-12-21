//! Where the widget goes: the taskbar band can sit on the bottom, the top or the left edge of
//! a display, so the top-left corner of the widget follows the work area of the chosen display.

use rune::NativeDisplayId;

#[derive(Debug, Clone)]
pub struct DisplayGeometry {
    pub pos_x: f64,
    pub pos_y: f64,
    pub size_w: f64,
    pub size_h: f64,
    pub work_x: f64,
    pub work_y: f64,
    pub work_w: f64,
    pub work_h: f64,
    pub scale: f64,
    pub native: Option<NativeDisplayId>,
}

/// Top-left of a widget of `height` points sitting in the taskbar band of `display`,
/// `offset_x` points from the display's left edge (or from the top edge on a left taskbar).
pub fn widget_origin(display: &DisplayGeometry, height: f32, offset_x: f32) -> (f32, f32) {
    let d = display;
    let scale = d.scale;
    let offset_x = offset_x.max(0.0);
    let h = height as f64 * scale;
    let disp_h = d.size_h;
    let work_bottom = d.work_y + d.work_h;
    let disp_bottom = d.pos_y + disp_h;
    let band = (disp_bottom - work_bottom).max(0.0);
    if d.work_x > d.pos_x + 4.0 && d.work_w < d.size_w - 4.0 {
        // Vertical taskbar on the left: put the widget just right of it, vertically centred.
        let x = (d.work_x - d.pos_x) / scale + 8.0 + offset_x as f64;
        let y = (d.work_y - d.pos_y + (d.work_h - h) / 2.0) / scale;
        return (x as f32, y.max(0.0) as f32);
    }
    if d.work_y > d.pos_y + 4.0 && d.work_h < disp_h - 4.0 {
        // Taskbar along the top.
        let y = (d.work_y - d.pos_y - h) / 2.0;
        return (offset_x, y.max(0.0) as f32);
    }
    // Taskbar along the bottom (the usual Windows 11 layout).
    let y = (work_bottom + (band - h) / 2.0 - d.pos_y) / scale;
    (offset_x, y.max(0.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_origin_sits_inside_the_taskbar_band() {
        // Primary 1920x1080, work area 1920x1032 -> bottom taskbar 48 px, widget 30 tall.
        let primary = DisplayGeometry {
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
        let (x, y) = widget_origin(&primary, 30.0, 12.0);
        assert_eq!(x, 12.0);
        assert_eq!(y, 1032.0 + (48.0 - 30.0) / 2.0);

        // Second screen at 125 %: work 2560x1392 at scale 1.25 -> band 48 px, widget 37.5 px.
        let second = DisplayGeometry {
            pos_x: 1920.0,
            pos_y: 0.0,
            size_w: 2560.0,
            size_h: 1440.0,
            work_x: 1920.0,
            work_y: 0.0,
            work_w: 2560.0,
            work_h: 1392.0,
            scale: 1.25,
            native: None,
        };
        let (x, y) = widget_origin(&second, 30.0, 12.0);
        assert_eq!(x, 12.0);
        let expected = (1392.0 + (48.0 - 30.0 * 1.25) / 2.0) / 1.25;
        assert!((y - expected as f32).abs() < 0.01, "y={y} expected={expected}");

        // Top taskbar: work area starts 40 px below the display top (scale 1).
        let top = DisplayGeometry {
            pos_x: 0.0,
            pos_y: 0.0,
            size_w: 1920.0,
            size_h: 1080.0,
            work_x: 0.0,
            work_y: 40.0,
            work_w: 1920.0,
            work_h: 1040.0,
            scale: 1.0,
            native: None,
        };
        assert_eq!(widget_origin(&top, 30.0, 12.0), (12.0, 5.0));

        // Vertical taskbar on the left: the widget sits just right of it, vertically centred.
        let left = DisplayGeometry {
            pos_x: 0.0,
            pos_y: 0.0,
            size_w: 1920.0,
            size_h: 1080.0,
            work_x: 48.0,
            work_y: 0.0,
            work_w: 1872.0,
            work_h: 1080.0,
            scale: 1.0,
            native: None,
        };
        assert_eq!(widget_origin(&left, 30.0, 12.0), (68.0, 525.0));

        // Moving the widget shifts it right, clamped at 0 on the left.
        assert_eq!(widget_origin(&primary, 30.0, 312.0).0, 312.0);
        assert_eq!(widget_origin(&primary, 30.0, 0.0).0, 0.0);
    }
}
