//! Property tests for `widget_origin`: the widget stays in its taskbar band on every side.

use anytaskbar::{DisplayGeometry, widget_origin};
use tear_pbt::prelude::*;

const EPS: f64 = 0.01;

/// Geometry for one of `side`'s taskbar sides: 0 = bottom, 1 = top, 2 = left.
fn geometry_gen(side: Gen<u8>) -> Gen<(u8, DisplayGeometry, f32, f32)> {
    let side_and_scale = gens::tuple((
        side,
        gens::constant_from([1.0_f64, 1.25, 1.5, 1.75, 2.0]),
        gens::tuple((
            gens::constant_from([0.0_f64, -1920.0, 1920.0, 100.0, -300.0]),
            gens::constant_from([0.0_f64, -1080.0, 50.0, -200.0]),
        )),
        gens::tuple((
            gens::u32_range(800..=3840).map(|v| v as f64),
            gens::u32_range(600..=2160).map(|v| v as f64),
        )),
    ));
    let band_and_offset = gens::tuple((
        // The band is at least 80 px; the tallest widget is 36 pt at scale 2.0 = 72 px.
        gens::u32_range(80..=160).map(|v| v as f64),
        gens::constant_from([20.0_f32, 30.0, 36.0]),
        gens::constant_from([0.0_f32, 12.0, 100.0, 312.0, -50.0]),
    ));
    gens::tuple((side_and_scale, band_and_offset)).map(
        |((side, scale, (pos_x, pos_y), (size_w, size_h)), (band, height, offset_x))| {
            let (work_x, work_y, work_w, work_h) = match side {
                0 => (pos_x, pos_y, size_w, size_h - band),
                1 => (pos_x, pos_y + band, size_w, size_h - band),
                _ => (pos_x + band, pos_y, size_w - band, size_h),
            };
            let display = DisplayGeometry {
                pos_x,
                pos_y,
                size_w,
                size_h,
                work_x,
                work_y,
                work_w,
                work_h,
                scale,
                native: None,
            };
            (side, display, height, offset_x)
        },
    )
}

#[tear_pbt::test]
fn widget_origin_stays_inside_the_taskbar_band() {
    property(
        geometry_gen(gens::constant_from([0u8, 2])),
        |cx, (side, display, height, offset_x): (u8, DisplayGeometry, f32, f32)| {
            let (x, y) = widget_origin(&display, height, offset_x);
            let (x, y) = (x as f64, y as f64);
            let scale = display.scale;
            let h = height as f64 * scale;
            cx.collect(if side == 0 { "bottom" } else { "left" });
            prop_assert!(x.is_finite() && x >= 0.0, "x={x} side={side}");
            prop_assert!(y.is_finite() && y >= 0.0, "y={y} side={side}");

            if side != 2 {
                // Bottom taskbars put the widget horizontally at the requested offset.
                prop_assert_eq!(
                    x,
                    offset_x.max(0.0) as f64,
                    "x={x} offset_x={offset_x} side={side}"
                );
                // The widget is centred in the bottom band, in physical pixels.
                let centre = y * scale + h / 2.0;
                let expected = (display.work_y - display.pos_y)
                    + display.work_h
                    + (display.size_h - display.work_h) / 2.0;
                prop_assert!(
                    (centre - expected).abs() <= EPS,
                    "bottom centre={centre} expected={expected} y={y} scale={scale}"
                );
            } else {
                // The widget sits just right of the vertical taskbar and is centred in the work area.
                let expected_x =
                    (display.work_x - display.pos_x) / scale + 8.0 + offset_x.max(0.0) as f64;
                prop_assert!(
                    (x - expected_x).abs() <= EPS,
                    "left x={x} expected_x={expected_x} offset_x={offset_x}"
                );
                let centre = y * scale + h / 2.0;
                let expected = (display.work_y - display.pos_y) + display.work_h / 2.0;
                prop_assert!(
                    (centre - expected).abs() <= EPS,
                    "left centre={centre} expected={expected} y={y} scale={scale}"
                );
            }

            // The widget fits vertically inside the display.
            prop_assert!(
                y * scale + h <= display.size_h + EPS,
                "widget bottom={} exceeds size_h={} side={side}",
                y * scale + h,
                display.size_h
            );
        },
    )
    .check();
}

/// The top taskbar needs its own property: tear found this branch returning y unscaled, so a
/// top taskbar at any scale other than 1 placed the widget off-centre.
#[tear_pbt::test]
fn top_taskbar_widget_origin_is_centred_in_points() {
    property(
        geometry_gen(gens::constant_from([1u8])),
        |cx, (_side, display, height, offset_x): (u8, DisplayGeometry, f32, f32)| {
            let (x, y) = widget_origin(&display, height, offset_x);
            let (x, y) = (x as f64, y as f64);
            let scale = display.scale;
            let h = height as f64 * scale;
            let band = display.size_h - display.work_h;
            cx.collect(if scale == 1.0 { "scale 1" } else { "scaled" });
            prop_assert_eq!(x, offset_x.max(0.0) as f64, "x={x} offset_x={offset_x}");
            // `widget_origin` returns display-local points, so the centred band reads in points too.
            let centre = y * scale + h / 2.0;
            prop_assert!(
                (centre - band / 2.0).abs() <= EPS,
                "top centre={centre} band={band} y={y} scale={scale}"
            );
        },
    )
    .check();
}
