//! The activity bar along the left edge: the views of the workspace, with the window's own
//! controls above them and the preferences of the application below.
use super::{chrome, theme};
use crate::app::{View, Workspace};
use cpui::{IconName as Icon, Ui};
use zerda_core::settings::Appearance;

/// Wide enough for the three window buttons of macOS at their usual spacing.
pub const WIDTH: f32 = 60.;

pub fn show(ui: &mut Ui<'_>, app: &mut Workspace) {
    let t = ui.theme();
    ui.column().w(WIDTH).h_fill().children(|ui| {
        ui.row()
            .w_fill()
            .h(chrome::HEIGHT)
            .pl(2)
            .gap(2)
            .items_center()
            .drag_window()
            .children(|ui| {
                #[cfg(target_os = "macos")]
                chrome::buttons(ui);
            });
        ui.column().w_fill().px(8).gap(4).children(|ui| {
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
                let color = if selected {
                    theme::accent_ink(t)
                } else {
                    t.muted_foreground
                };
                let (_, r) = ui
                    .row()
                    .size(44, 40)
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
                        if view == View::Capture && app.capture.active() {
                            ui.stack().children(|ui| {
                                ui.icon(icon).size(19).text_color(color);
                                ui.row()
                                    .size(7, 7)
                                    .rounded_full()
                                    .bg(t.success)
                                    .self_start()
                                    .justify_self_end()
                                    .children(|_| {});
                            });
                        } else {
                            ui.icon(icon).size(19).text_color(color);
                        }
                    });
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
        ui.column().w_fill().px(8).pb(10).gap(4).children(|ui| {
            let appearance = ui
                .button("外观")
                .icon(if t.is_dark() { Icon::Moon } else { Icon::Sun })
                .icon_only()
                .ghost()
                .tooltip("切换外观")
                .response();
            ui.dropdown_menu(&appearance).children(|ui| {
                for (name, style) in [
                    ("跟随系统", Appearance::System),
                    ("浅色", Appearance::Light),
                    ("深色", Appearance::Dark),
                ] {
                    if ui.menu_item(name).clicked() {
                        app.settings.appearance = style;
                    }
                }
            });
            if ui
                .button("设置")
                .icon(Icon::Settings)
                .icon_only()
                .ghost()
                .tooltip("设置")
                .clicked()
            {
                app.open_settings(ui);
            }
        });
    });
}
