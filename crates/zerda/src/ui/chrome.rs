//! The strip at the top of the left panel: the window's own buttons, then the workspace and the
//! controls that belong to the panel rather than to a request.
use crate::app::Workspace;
use cpui::{IconName as Icon, Ui};

pub const HEIGHT: f32 = 46.;

/// The width the island keeps for the three window buttons of macOS at their usual spacing.
#[cfg(target_os = "macos")]
pub const BUTTONS: f32 = 68.;

/// The cell and the dot of a window button of macOS: 12 pixel dots, 8 pixels apart.
#[cfg(target_os = "macos")]
const CELL: f32 = 20.;
#[cfg(target_os = "macos")]
const DOT: f32 = 12.;

/// The controls of the side panel, for the header that the left panel already has.
pub fn workspace(ui: &mut Ui<'_>, app: &mut Workspace) {
    super::sidebar::workspace(ui, app);
    if super::small_button(ui, "收起侧栏", Icon::Sidebar) {
        app.sidebar = false;
    }
}

#[cfg(target_os = "macos")]
pub fn buttons(ui: &mut Ui<'_>) {
    use cpui::{Color, Rect};
    let maximized = ui.window_maximized();
    let pointer = ui.pointer();
    for (label, icon, color) in [
        ("关闭窗口", Icon::Close, 0xff5e57),
        ("最小化", Icon::Minus, 0xffbd2e),
        (
            if maximized { "还原" } else { "缩放" },
            Icon::Plus,
            0x28c840,
        ),
    ] {
        // The glyphs show while the pointer is over the group, as in the system's own buttons.
        // The rectangle of the last layout is kept, as it is known only after the row is drawn.
        let key = ("window-button", label);
        let last: Rect = ui.local(key, Rect::default);
        let hovered = pointer.is_some_and(|(x, y)| last.contains(x, y));
        let (_, r) = ui
            .row()
            .size(CELL, 24)
            .center()
            .children_with_response(|ui| {
                ui.row()
                    .size(DOT, DOT)
                    .rounded_full()
                    .bg(Color::hex(color))
                    .center()
                    .children(|ui| {
                        if hovered {
                            ui.icon(icon)
                                .size(DOT - 4.)
                                .text_color(Color::hex(0x502517));
                        }
                    });
            });
        ui.tooltip(&r, label);
        ui.local_mut(key, Rect::default, |rect| *rect = r.rect());
        if r.clicked() {
            match icon {
                Icon::Close => ui.request_close(),
                Icon::Minus => ui.minimize_window(),
                _ => ui.set_window_maximized(!maximized),
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn buttons(ui: &mut Ui<'_>) {
    if super::small_button(ui, "最小化", Icon::Minus) {
        ui.minimize_window();
    }
    let maximized = ui.window_maximized();
    let (label, icon) = if maximized {
        ("还原", Icon::WindowRestore)
    } else {
        ("最大化", Icon::WindowMaximize)
    };
    if ui
        .button(label)
        .icon(icon)
        .small()
        .icon_only()
        .ghost()
        .tooltip(label)
        .maximize_button()
        .clicked()
    {
        ui.set_window_maximized(!maximized);
    }
    if super::small_button(ui, "关闭窗口", Icon::Close) {
        ui.request_close();
    }
}
