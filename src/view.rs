//! Panel view: three quota meters, a history chart and the settings rows.

use chrono::{DateTime, Local, Utc};
use rune::tok::{self, radius, space, type_};
use rune::{Color, Cx, El, Shape, TextStyle, canvas, col, el, row, spacer, text};

use crate::api::{Meter, Usage};
use crate::history::{AlignX, AlignY, RANGE_7D_MS, RANGE_24H_MS, Sample, ThemeMode};
use crate::icon::Severity;
use crate::{State, history};

const RING_SIZE: f32 = 56.0;
const SPARK_W: f32 = 100.0;
const SPARK_H: f32 = 22.0;
const CHART_W: f32 = 100.0;
const CHART_H: f32 = 88.0;

const ROLLING: Color = Color { r: 0.04, g: 0.52, b: 1.0, a: 1.0 };
const WEEKLY: Color = Color { r: 0.75, g: 0.35, b: 0.95, a: 1.0 };
const MONTHLY: Color = Color { r: 1.0, g: 0.62, b: 0.04, a: 1.0 };

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = match s.settings.theme {
        ThemeMode::System => cx.system_dark(),
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
    };
    let base = tok::theme(dark);
    let t = apply_opacity(base, opacity_alpha(s.settings.opacity));

    let header = if s.show_settings {
        row()
            .w_full()
            .items_center()
            .justify_between()
            .child(
                col()
                    .gap(1.0)
                    .child(text("Réglages").font(type_::TITLE).color(t.text))
                    .child(text("Thème, opacité, position, écran").font(type_::LABEL).color(t.text_secondary)),
            )
            .child(
                row()
                    .gap(6.0)
                    .child(tiny_button(
                        "settings-back",
                        "Retour",
                        false,
                        &t,
                        dark,
                        |s: &mut State, _tx: &mut rune::Tx| {
                            s.show_settings = false;
                        },
                    ))
                    .child(tiny_button("close", "✕", false, &t, dark, |_s: &mut State, tx: &mut rune::Tx| {
                        tx.close_window();
                    })),
            )
    } else {
        row()
            .w_full()
            .items_center()
            .justify_between()
            .child(
                col()
                    .gap(1.0)
                    .child(text("OpenCode Go").font(type_::TITLE).color(t.text))
                    .child(text(status_line(s)).font(type_::LABEL).color(t.text_secondary)),
            )
            .child(
                row()
                    .gap(6.0)
                    .child(tiny_button(
                        "open-settings",
                        "Réglages",
                        false,
                        &t,
                        dark,
                        |s: &mut State, _tx: &mut rune::Tx| {
                            s.show_settings = true;
                        },
                    ))
                    .child(tiny_button(
                        "refresh",
                        if s.loading { "…" } else { "↻" },
                        false,
                        &t,
                        dark,
                        |s: &mut State, _tx: &mut rune::Tx| {
                            s.loading = true;
                            request_refresh(s);
                        },
                    ))
                    .child(tiny_button("close", "✕", false, &t, dark, |_s: &mut State, tx: &mut rune::Tx| {
                        tx.close_window();
                    })),
            )
    };

    let mut panel = col().w_full().h_full().padding(space::S6).gap(space::S3).fill(t.bg).child(header);

    if s.show_settings {
        return panel.child(settings_body(s, &t, dark)).child(spacer()).child(footer(s, &t));
    }

    let body = match &s.usage {
        Some(usage) => usage_body(s, usage, &t, dark),
        None if s.error.is_some() => el(),
        None => col()
            .w_full()
            .grow(1.0)
            .center()
            .child(text("Chargement du quota…").font(type_::BODY).color(t.text_secondary)),
    };

    let banner_text = if dark {
        Color { r: 1.0, g: 0.62, b: 0.58, a: 1.0 }
    } else {
        Color { r: 0.62, g: 0.12, b: 0.1, a: 1.0 }
    };
    let error_banner = match &s.error {
        Some(err) => Some(
            row()
                .w_full()
                .px(space::S3)
                .py(space::S2)
                .radius(radius::MD)
                .fill(Color { r: 1.0, g: 0.27, b: 0.23, a: 0.14 })
                .child(
                    text(err.clone())
                        .font(TextStyle::new(12.0, 500.0))
                        .color(banner_text)
                        .wrap()
                        .grow(1.0),
                ),
        ),
        None => None,
    };

    if let Some(banner) = error_banner {
        panel = panel.child(banner);
    }
    panel.child(body).child(spacer()).child(settings_card(s, &t, dark)).child(footer(s, &t))
}

/// Multiplies the opacity of the surfaces that make up the panel background.
fn apply_opacity(mut t: tok::Theme, alpha: f32) -> tok::Theme {
    if alpha >= 0.999 {
        return t;
    }
    let fade = |c: Color| Color { a: c.a * alpha, ..c };
    t.bg = fade(t.bg);
    t.card = fade(t.card);
    t.card_border = fade(t.card_border);
    t.separator = fade(t.separator);
    t.control_track = fade(t.control_track);
    t.control_off = fade(t.control_off);
    t.hover = fade(t.hover);
    t.press = fade(t.press);
    t.edge = fade(t.edge);
    t
}

fn opacity_alpha(opacity: u8) -> f32 {
    (opacity.clamp(40, 100) as f32) / 100.0
}

fn settings_body(s: &State, t: &tok::Theme, dark: bool) -> El {
    let theme = setting_row(
        "Thème",
        segmented(
            "theme",
            vec![
                ("Système".to_string(), s.settings.theme == ThemeMode::System),
                ("Clair".to_string(), s.settings.theme == ThemeMode::Light),
                ("Sombre".to_string(), s.settings.theme == ThemeMode::Dark),
            ],
            dark,
            |s: &mut State, i: usize| {
                s.settings.theme = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark][i.min(2)];
                history::save_settings(&s.settings);
                crate::sync_menu(s);
            },
        ),
        t,
    );

    let opacity = setting_row(
        "Opacité",
        segmented(
            "opacity",
            vec![
                ("100 %".to_string(), s.settings.opacity >= 100),
                ("90 %".to_string(), s.settings.opacity == 90),
                ("80 %".to_string(), s.settings.opacity == 80),
                ("70 %".to_string(), s.settings.opacity == 70),
            ],
            dark,
            |s: &mut State, i: usize| {
                s.settings.opacity = [100u8, 90, 80, 70][i.min(3)];
                history::save_settings(&s.settings);
                crate::sync_menu(s);
            },
        ),
        t,
    );

    let horizontal = setting_row(
        "Horizontal",
        segmented(
            "align-x",
            vec![
                ("Gauche".to_string(), s.settings.align_x == AlignX::Start),
                ("Centre".to_string(), s.settings.align_x == AlignX::Center),
                ("Droite".to_string(), s.settings.align_x == AlignX::End),
            ],
            dark,
            |s: &mut State, i: usize| {
                s.settings.align_x = [AlignX::Start, AlignX::Center, AlignX::End][i.min(2)];
                history::save_settings(&s.settings);
                crate::apply_position(s);
                crate::sync_menu(s);
            },
        ),
        t,
    );

    let vertical = setting_row(
        "Vertical",
        segmented(
            "align-y",
            vec![
                ("Haut".to_string(), s.settings.align_y == AlignY::Top),
                ("Centre".to_string(), s.settings.align_y == AlignY::Center),
                ("Bas".to_string(), s.settings.align_y == AlignY::Bottom),
            ],
            dark,
            |s: &mut State, i: usize| {
                s.settings.align_y = [AlignY::Top, AlignY::Center, AlignY::Bottom][i.min(2)];
                history::save_settings(&s.settings);
                crate::apply_position(s);
                crate::sync_menu(s);
            },
        ),
        t,
    );

    let selected = crate::selected_display_key(s);
    let mut screen_labels: Vec<(String, bool)> = Vec::new();
    let mut screen_keys: Vec<String> = Vec::new();
    if s.displays.is_empty() {
        screen_labels.push(("Aucun écran détecté".to_string(), true));
        screen_keys.push(String::new());
    } else {
        for display in &s.displays {
            screen_labels.push((display.label.clone(), selected.as_deref() == Some(display.key.as_str())));
            screen_keys.push(display.key.clone());
        }
    }
    let screen_header = row()
        .w_full()
        .items_center()
        .justify_between()
        .child(text("Écran").font(type_::SECTION).color(t.text_secondary))
        .child(
            text("panneau + widget")
                .font(TextStyle::new(10.5, 400.0))
                .color(t.text_secondary),
        );
    let screen_control = segmented("screen", screen_labels, dark, move |s: &mut State, i: usize| {
            if let Some(key) = screen_keys.get(i)
                && !key.is_empty()
            {
                crate::log_info(&format!("réglages: écran choisi {key:?}"));
                s.settings.screen = Some(key.clone());
                history::save_settings(&s.settings);
                crate::apply_position(s);
                crate::sync_menu(s);
            }
        });

    let flags = s.settings.tray_flags();
    let tray_icon_card = col()
        .w_full()
        .gap(space::S2)
        .padding(space::S3)
        .radius(radius::LG)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(text("Fenêtres affichées").font(type_::SECTION).color(t.text_secondary))
                .child(
                    text("icône : la plus haute · widget : toutes")
                        .font(TextStyle::new(10.5, 400.0))
                        .color(t.text_secondary),
                ),
        )
        .child(switch("tray-rolling-toggle", "Fenêtre 5 h", flags[0], t, dark, |s: &mut State| {
            crate::toggle_tray_meter(s, 0);
        }))
        .child(switch("tray-weekly-toggle", "Semaine", flags[1], t, dark, |s: &mut State| {
            crate::toggle_tray_meter(s, 1);
        }))
        .child(switch("tray-monthly-toggle", "Mois", flags[2], t, dark, |s: &mut State| {
            crate::toggle_tray_meter(s, 2);
        }));

    let taskbar_widget_card = col()
        .w_full()
        .gap(space::S2)
        .padding(space::S3)
        .radius(radius::LG)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(switch(
            "taskbar-widget-toggle",
            "Widget sur la barre des tâches",
            s.settings.taskbar_widget,
            t,
            dark,
            |s: &mut State| {
                s.settings.taskbar_widget = !s.settings.taskbar_widget;
                history::save_settings(&s.settings);
                crate::sync_widget(s);
                crate::sync_menu(s);
            },
        ))
        .child(
            row()
                .w_full()
                .h(28.0)
                .items_center()
                .justify_between()
                .child(text("Décalage horizontal").font(type_::BODY).color(t.text))
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(tiny_button("widget-offset-left", "−", false, t, dark, |s: &mut State, _tx: &mut rune::Tx| {
                            crate::move_widget(s, -24);
                        }))
                        .child(
                            text(format!("{} pt", s.settings.widget_offset_x))
                                .key("widget-offset-value")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(t.text),
                        )
                        .child(tiny_button("widget-offset-right", "+", false, t, dark, |s: &mut State, _tx: &mut rune::Tx| {
                            crate::move_widget(s, 24);
                        })),
                ),
        );

    let card = |child: El| {
        col()
            .w_full()
            .padding(space::S3)
            .radius(radius::LG)
            .fill(t.card)
            .border(1.0, t.card_border)
            .child(child)
    };

    col()
        .w_full()
        .gap(space::S3)
        .child(card(theme))
        .child(card(opacity))
        .child(
            col()
                .w_full()
                .gap(space::S2)
                .padding(space::S3)
                .radius(radius::LG)
                .fill(t.card)
                .border(1.0, t.card_border)
                .child(horizontal)
                .child(vertical),
        )
        .child(card(col().w_full().gap(space::S2).child(screen_header).child(screen_control)))
        .child(taskbar_widget_card)
        .child(tray_icon_card)
}

fn setting_row(label: &'static str, control: El, t: &tok::Theme) -> El {
    row()
        .w_full()
        .h(28.0)
        .items_center()
        .justify_between()
        .child(text(label).font(type_::BODY).color(t.text))
        .child(control)
}

fn segmented(
    key: &'static str,
    options: Vec<(String, bool)>,
    dark: bool,
    handler: impl Fn(&mut State, usize) + Clone + 'static,
) -> El {
    let base = tok::theme(dark);
    let mut row_el = row().gap(4.0);
    for (i, (label, selected)) in options.into_iter().enumerate() {
        let handler = handler.clone();
        let button = el()
            .key(format!("{key}-{i}"))
            .role("button")
            .label(label.clone())
            .h(24.0)
            .px(space::S2)
            .center()
            .radius(radius::MD)
            .fill(if selected { tok::accent(0, dark) } else { base.control_off })
            .hover(base.hover)
            .on_press(move |s: &mut State, _tx: &mut rune::Tx| handler(s, i))
            .child(
                text(label)
                    .font(TextStyle::new(12.0, 500.0))
                    .color(if selected { base.bg } else { base.text }),
            );
        row_el = row_el.child(button);
    }
    row_el
}

fn status_line(s: &State) -> String {
    if s.loading && s.usage.is_none() {
        return "Chargement…".to_string();
    }
    match &s.updated_at {
        Some(at) => format!("Mis à jour {}", ago(at)),
        None => "Aucune donnée".to_string(),
    }
}

fn ago(at: &DateTime<Local>) -> String {
    let secs = (Local::now() - *at).num_seconds().max(0);
    if secs < 60 {
        "à l'instant".to_string()
    } else if secs < 3600 {
        format!("il y a {} min", secs / 60)
    } else {
        format!("il y a {} h", secs / 3600)
    }
}

fn usage_body(s: &State, usage: &Usage, t: &tok::Theme, dark: bool) -> El {
    let range = if s.settings.chart_range_7d { RANGE_7D_MS } else { RANGE_24H_MS };
    let samples: Vec<Sample> = s.history.range(range).copied().collect();

    let cards = col()
        .w_full()
        .gap(space::S2)
        .child(meter_card(
            "rolling",
            "Fenêtre 5 h",
            &usage.rolling,
            ROLLING,
            &samples,
            range,
            &s.settings,
            t,
        ))
        .child(meter_card(
            "weekly",
            "Semaine",
            &usage.weekly,
            WEEKLY,
            &samples,
            range,
            &s.settings,
            t,
        ))
        .child(meter_card(
            "monthly",
            "Mois",
            &usage.monthly,
            MONTHLY,
            &samples,
            range,
            &s.settings,
            t,
        ));

    let chart_header = row()
        .w_full()
        .items_center()
        .justify_between()
        .child(text("Historique").font(type_::SECTION).color(t.text_secondary))
        .child(
            row()
                .gap(4.0)
                .child(tiny_button(
                    "range-24h",
                    "24 h",
                    !s.settings.chart_range_7d,
                    t,
                    dark,
                    |s: &mut State, _tx: &mut rune::Tx| set_range(s, false),
                ))
                .child(tiny_button(
                    "range-7d",
                    "7 j",
                    s.settings.chart_range_7d,
                    t,
                    dark,
                    |s: &mut State, _tx: &mut rune::Tx| set_range(s, true),
                )),
        );

    let chart = canvas(history_chart(&samples, range, t.separator, t.control_track))
        .key("history-chart")
        .w_full()
        .h(CHART_H);

    let chart_card = col()
        .w_full()
        .gap(space::S2)
        .padding(space::S3)
        .radius(radius::LG)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(chart_header)
        .child(chart);

    col().w_full().gap(space::S3).child(cards).child(chart_card)
}

fn set_range(s: &mut State, seven_days: bool) {
    s.settings.chart_range_7d = seven_days;
    history::save_settings(&s.settings);
}

#[allow(clippy::too_many_arguments)]
fn meter_card(
    key: &'static str,
    title: &str,
    meter: &Meter,
    color: Color,
    samples: &[Sample],
    range: i64,
    settings: &history::Settings,
    t: &tok::Theme,
) -> El {
    let used = if meter.rate_limited() { 100 } else { meter.used() };
    let severity = Severity::for_percent(used, meter.rate_limited(), settings.warn_at, settings.critical_at);
    let sev_color = severity.rune_color();

    let ring = canvas(ring_shape(used, sev_color, t.control_track, RING_SIZE))
        .key([key, "ring"].concat())
        .size(RING_SIZE, RING_SIZE);

    let spark = canvas(sparkline(samples, meter_field(key), color, range, SPARK_W, SPARK_H, t.separator))
        .key([key, "spark"].concat())
        .w_full()
        .h(SPARK_H);

    let info = col()
        .grow(1.0)
        .gap(2.0)
        .child(row().w_full().items_center().justify_between()
            .child(text(title).font(type_::SECTION).color(t.text_secondary))
            .child(text(format!("{used} %")).font(TextStyle::new(13.0, 600.0)).color(if severity != Severity::Ok { sev_color } else { t.text })))
        .child(text(reset_line(meter)).font(TextStyle::new(11.5, 400.0)).color(t.text_secondary))
        .child(spark);

    row()
        .key(key)
        .w_full()
        .gap(space::S3)
        .items_center()
        .padding(space::S3)
        .radius(radius::LG)
        .fill(t.card)
        .border(1.0, if severity == Severity::Critical { Color { a: 0.55, ..sev_color } } else { t.card_border })
        .child(ring)
        .child(info)
}

fn meter_field(key: &str) -> fn(&Sample) -> u8 {
    match key {
        "rolling" => |s: &Sample| s.rolling,
        "weekly" => |s: &Sample| s.weekly,
        _ => |s: &Sample| s.monthly,
    }
}

fn reset_line(meter: &Meter) -> String {
    let remaining = 100u8.saturating_sub(if meter.rate_limited() { 100 } else { meter.used() });
    let head = if meter.rate_limited() {
        "Limite atteinte".to_string()
    } else {
        format!("Reste {remaining} %")
    };
    match meter.resets_at().map(until_text) {
        Some(when) if when == "maintenant" => format!("{head} · réinit. imminente"),
        Some(when) => format!("{head} · réinit. dans {when}"),
        None => head,
    }
}

pub fn until_text(at: DateTime<Utc>) -> String {
    let secs = (at - Utc::now()).num_seconds();
    if secs <= 0 {
        return "maintenant".to_string();
    }
    // Round up to the next minute so a window with 2 h 59 min 30 s left reads "3 h 00 min".
    let minutes = (secs + 59) / 60;
    if minutes < 60 {
        format!("{minutes} min")
    } else if minutes < 1440 {
        format!("{} h {:02} min", minutes / 60, minutes % 60)
    } else {
        format!("{} j {} h", minutes / 1440, (minutes % 1440) / 60)
    }
}

fn settings_card(s: &State, t: &tok::Theme, dark: bool) -> El {
    let alerts = switch(
        "alerts-toggle",
        "Alertes Windows",
        s.settings.alerts_enabled,
        t,
        dark,
        |s: &mut State| {
            s.settings.alerts_enabled = !s.settings.alerts_enabled;
            history::save_settings(&s.settings);
            request_refresh(s);
            crate::sync_menu(s);
        },
    );
    let login_on = s.launch_at_login.is_some_and(|status| status.is_enabled());
    let login = switch(
        "login-toggle",
        "Lancer au démarrage",
        login_on,
        t,
        dark,
        |s: &mut State| {
            crate::toggle_launch_at_login(s);
            crate::sync_menu(s);
        },
    );
    col()
        .w_full()
        .gap(space::S2)
        .padding(space::S3)
        .radius(radius::LG)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(alerts)
        .child(login)
}

fn switch(
    key: &'static str,
    label: &'static str,
    on: bool,
    t: &tok::Theme,
    dark: bool,
    handler: impl Fn(&mut State) + 'static,
) -> El {
    let knob = el()
        .key([key, "-knob"].concat())
        .size(14.0, 14.0)
        .radius(7.0)
        .fill(t.knob)
        .absolute(if on { 18.0 } else { 2.0 }, 2.0);
    let toggle = el()
        .key(key)
        .role("switch")
        .label(label)
        .checked(on)
        .focusable(true)
        .size(34.0, 18.0)
        .radius(9.0)
        .fill(if on { tok::accent(0, dark) } else { t.control_track })
        .on_press(move |s: &mut State| handler(s))
        .child(knob);
    row()
        .w_full()
        .h(24.0)
        .items_center()
        .justify_between()
        .child(text(label).font(type_::BODY).color(t.text))
        .child(toggle)
}

fn footer(s: &State, t: &tok::Theme) -> El {
    let source = match &s.key_source {
        Some(path) => {
            let short = path
                .split(['/', '\\'])
                .filter(|part| !part.is_empty())
                .rev()
                .take(2)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("/");
            format!("Clé : {short}")
        }
        None => "Clé : introuvable".to_string(),
    };
    row()
        .w_full()
        .items_center()
        .justify_between()
        .child(text(source).font(TextStyle::new(10.5, 400.0)).color(t.text_secondary))
        .child(text("API opencode.ai").font(TextStyle::new(10.5, 400.0)).color(t.text_secondary))
}

fn tiny_button(
    key: &'static str,
    label: &'static str,
    selected: bool,
    t: &tok::Theme,
    dark: bool,
    handler: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    let base = tok::theme(dark);
    el()
        .key(key)
        .role("button")
        .label(label)
        .h(24.0)
        .min_w(24.0)
        .px(space::S2)
        .center()
        .radius(radius::MD)
        .fill(if selected { tok::accent(0, dark) } else { t.control_off })
        .hover(t.hover)
        .on_press(move |s: &mut State, tx: &mut rune::Tx| handler(s, tx))
        .child(text(label).font(TextStyle::new(12.0, 500.0)).color(if selected { base.bg } else { t.text }))
}

fn request_refresh(s: &mut State) {
    if let Some(tx) = &s.refresh_tx {
        let _ = tx.send(());
    }
}

/// Circular progress ring drawn as a stroked polyline.
fn ring_shape(used: u8, color: Color, track: Color, size: f32) -> Shape {
    let c = size / 2.0;
    let r = size / 2.0 - 5.0;
    let width = 6.0;
    let circle = |from: f32, to: f32| -> Vec<[f32; 2]> {
        let steps = 48.max(((to - from).abs() / std::f32::consts::TAU * 48.0).ceil() as usize);
        (0..=steps)
            .map(|i| {
                let a = from + (to - from) * i as f32 / steps as f32;
                let (sin, cos) = a.sin_cos();
                [c + cos * r, c + sin * r]
            })
            .collect()
    };
    let start = -std::f32::consts::FRAC_PI_2;
    let mut s = Shape::new().stroke(circle(start, start + std::f32::consts::TAU), width, track);
    let frac = used.min(100) as f32 / 100.0;
    if frac > 0.0 {
        s = s.stroke(circle(start, start + frac * std::f32::consts::TAU), width, color);
    }
    s.view_box(size, size)
}

fn value_points(samples: &[Sample], field: fn(&Sample) -> u8, range: i64, w: f32, h: f32) -> Vec<[f32; 2]> {
    let now = Utc::now().timestamp_millis();
    let start = now - range;
    let pad = 2.5;
    samples
        .iter()
        .filter_map(|s| {
            if s.t < start || s.t > now {
                return None;
            }
            let x = (s.t - start) as f32 / range as f32 * w;
            let y = h - pad - (field(s).min(100) as f32 / 100.0) * (h - 2.0 * pad);
            Some([x, y])
        })
        .collect()
}

fn sparkline(
    samples: &[Sample],
    field: fn(&Sample) -> u8,
    color: Color,
    range: i64,
    w: f32,
    h: f32,
    base: Color,
) -> Shape {
    let points = value_points(samples, field, range, w, h);
    let mut shape = Shape::new().line([0.0, h - 0.5], [w, h - 0.5], 1.0, rune::LineCap::Butt, base);
    if points.len() >= 2 {
        shape = shape.stroke(points, 1.6, color);
    } else if points.len() == 1 {
        let [x, y] = points[0];
        shape = shape.stroke(vec![[x - 1.0, y], [x + 1.0, y]], 1.8, color);
    }
    shape.view_box(w, h)
}

fn history_chart(samples: &[Sample], range: i64, grid: Color, _track: Color) -> Shape {
    let w = CHART_W;
    let h = CHART_H;
    let mut shape = Shape::new();
    // 50 % and 100 % guides.
    for frac in [0.5f32, 1.0] {
        let y = h - 2.5 - frac * (h - 5.0);
        shape = shape.line([0.0, y], [w, y], 1.0, rune::LineCap::Butt, grid);
    }
    let mut any = false;
    for (field, color) in [
        (meter_field("rolling") as fn(&Sample) -> u8, ROLLING),
        (meter_field("weekly"), WEEKLY),
        (meter_field("monthly"), MONTHLY),
    ] {
        let points = value_points(samples, field, range, w, h);
        if points.len() >= 2 {
            any = true;
            shape = shape.stroke(points, 1.8, color);
        } else if points.len() == 1 {
            any = true;
            let [x, y] = points[0];
            shape = shape.stroke(vec![[x - 1.0, y], [x + 1.0, y]], 2.0, color);
        }
    }
    if !any {
        let msg_y = h / 2.0 - 8.0;
        shape = shape.line([8.0, msg_y], [w - 8.0, msg_y], 1.0, rune::LineCap::Butt, grid);
    }
    shape.view_box(w, h)
}

