//! The activity bar: the views of the workspace at the top of the left panel, and the
//! preferences of the application at its foot.
use super::theme;
use crate::app::{View, Workspace};
use cpui::{IconName as Icon, Response, Ui};
use zerda_settings::{Appearance, Settings};

/// A square button of the activity bar: an icon that takes the accent while its view is the one
/// at hand, and a dot while the capture proxy listens.
fn item(ui: &mut Ui<'_>, side: f32, icon: Icon, selected: bool, listening: bool) -> Response {
    let t = ui.theme();
    let color = if selected {
        theme::accent_ink(t)
    } else {
        t.muted_foreground
    };
    let (_, r) = ui
        .row()
        .size(side, side)
        .center()
        .rounded(t.radius)
        .when(selected, |s| s.bg(theme::tint(t)))
        .hover(|s| {
            s.bg(if selected {
                theme::tint(t)
            } else {
                theme::quiet(t)
            })
        })
        .children_with_response(|ui| {
            if listening {
                ui.stack().children(|ui| {
                    ui.icon(icon).size(icon_size(side)).text_color(color);
                    ui.row()
                        .size(7, 7)
                        .rounded_full()
                        .bg(t.success)
                        .self_start()
                        .justify_self_end()
                        .children(|_| {});
                });
            } else {
                ui.icon(icon).size(icon_size(side)).text_color(color);
            }
        });
    r
}

/// The size of the icon of a button as wide as `side`.
fn icon_size(side: f32) -> f32 {
    if side >= 38. { 19. } else { 17. }
}

/// The width of the activity bar: as wide as the settings ask for, and never narrower than the
/// window buttons of macOS need at their usual spacing.
pub fn island_width(settings: &Settings) -> f32 {
    let rail = settings.rail_width as f32;
    #[cfg(target_os = "macos")]
    let rail = rail.max(super::chrome::BUTTONS);
    rail
}

pub fn show(ui: &mut Ui<'_>, app: &mut Workspace) {
    let t = ui.theme();
    let width = island_width(&app.settings);
    // The buttons are squares of the same size, kept in the middle of the bar.
    let side = (app.settings.rail_width as f32 - 12.).min(40.);
    let margin = (width - side) / 2.;
    ui.column().w(width).h_fill().children(|ui| {
        ui.column().w_fill().px(margin).gap(4).children(|ui| {
            for (view, icon, name, count) in [
                (
                    View::Collection,
                    Icon::Folders,
                    "集合",
                    app.saved.len() + app.examples.len(),
                ),
                (View::History, Icon::History, "历史", app.history.len()),
                (
                    View::Environments,
                    Icon::Layers,
                    "环境",
                    app.environments.len(),
                ),
                (View::Capture, Icon::Wifi, "抓包", 0),
            ] {
                let selected = match view {
                    View::Collection => matches!(app.view, View::Collection | View::Runner),
                    other => app.view == other,
                };
                let r = item(
                    ui,
                    side,
                    icon,
                    selected,
                    view == View::Capture && app.capture.active(),
                );
                ui.tooltip(
                    &r,
                    if view == View::Capture {
                        name.to_owned()
                    } else {
                        format!("{name} · {count}")
                    },
                );
                if r.clicked() {
                    // Choosing the view at hand shows or hides its panel, as in any activity bar.
                    if selected && app.sidebar {
                        app.sidebar = false;
                    } else {
                        app.view = view;
                        app.sidebar = true;
                    }
                }
            }
        });
        ui.spacer();
        ui.column()
            .w_fill()
            .px(margin)
            .pb(10)
            .gap(4)
            .children(|ui| {
                let dark = t.is_dark();
                let appearance = item(
                    ui,
                    side,
                    if dark { Icon::Moon } else { Icon::Sun },
                    false,
                    false,
                );
                ui.tooltip(
                    &appearance,
                    if dark {
                        "切换到浅色"
                    } else {
                        "切换到深色"
                    },
                );
                if appearance.clicked() {
                    app.settings.appearance = if dark {
                        Appearance::Light
                    } else {
                        Appearance::Dark
                    };
                }
                let settings = item(ui, side, Icon::Settings, false, false);
                ui.tooltip(&settings, "设置");
                if settings.clicked() {
                    app.open_settings(ui);
                }
            });
    });
}
