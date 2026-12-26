mod address;
mod art;
mod checks;
mod chrome;
mod dialogs;
mod editor;
mod rail;
mod response;
mod runner;
mod settings;
mod sidebar;
mod streaming;
mod tabs;
pub(crate) mod theme;
mod tools;
mod uploads;

use crate::app::{Editor, Source, View, Workspace, settings_window};
use cpui::{App, FontSpec, IconName as Icon, Options, Shortcut, Ui};
pub use theme::{dark, light};
use zerda_model::{Body, Protocol};
use zerda_settings::{ResponsePosition, Settings};

/// The fonts a window opens with: the families the settings name, ahead of the system's own.
pub fn with_fonts(options: Options, settings: &Settings) -> Options {
    let mut options = options;
    if let Some(name) = settings.ui_font.family() {
        options = options.font(FontSpec::Name(name.into()));
    }
    if let Some(name) = settings.mono_font.family() {
        options = options.mono_font(FontSpec::Name(name.into()));
    }
    options
}

/// The transparent margin a window with rounded corners keeps around its shell, for the shadow.
pub const FRAME: f32 = 10.;

/// The narrowest the card of a request is before the response goes back below it, at the font
/// size of 14.
const SIDE_MIN: f32 = 640.;

fn icon_button(ui: &mut Ui<'_>, label: &str, icon: Icon) -> bool {
    ui.button(label)
        .icon(icon)
        .icon_only()
        .ghost()
        .tooltip(label)
        .clicked()
}
fn small_button(ui: &mut Ui<'_>, label: &str, icon: Icon) -> bool {
    ui.button(label)
        .icon(icon)
        .icon_only()
        .small()
        .ghost()
        .tooltip(label)
        .clicked()
}
/// The button that moves the response between the bottom and the right of the request. A card
/// too narrow for both asks for the side panel to be folded away first.
fn position_button(ui: &mut Ui<'_>, settings: &mut Settings, sidebar: &mut bool, side: bool) {
    let right = settings.response_position == ResponsePosition::Right;
    if side {
        if small_button(ui, "响应面板移到底部", Icon::PanelBottom) {
            settings.response_position = ResponsePosition::Bottom;
        }
    } else if right && *sidebar {
        if small_button(ui, "收起侧栏，在右侧显示响应", Icon::PanelRight) {
            *sidebar = false;
        }
    } else if right {
        small_button(ui, "窗口较窄，响应面板固定在底部", Icon::PanelBottom);
    } else if small_button(ui, "响应面板移到右侧", Icon::PanelRight) {
        settings.response_position = ResponsePosition::Right;
    }
}
/// A header that keeps its tools at the right edge, and wraps them below the title when the
/// pane is too narrow for both.
fn header(ui: &mut Ui<'_>, title: impl FnOnce(&mut Ui<'_>), tools: impl FnOnce(&mut Ui<'_>)) {
    ui.flow()
        .w_fill()
        .gap(10)
        .gap_y(8)
        .items_center()
        .children(|ui| {
            ui.row().gap(10).items_center().children(title);
            ui.row().w_fill().gap(10).items_center().children(|ui| {
                ui.spacer();
                tools(ui);
            });
        });
}
const SEND_KEYS: &str = if cfg!(target_os = "macos") {
    "⌘ Enter"
} else {
    "Ctrl + Enter"
};
fn shortcut(ui: &Ui<'_>, key: Shortcut) -> bool {
    ui.shortcut_pressed(key)
        && ![
            "import",
            "run",
            "save",
            "delete",
            "clear",
            "exit",
            "discard",
            "env-delete",
            "env-save",
            "switch",
            "folder",
            "folder-delete",
        ]
        .iter()
        .any(|id| ui.is_dialog_open(id))
}
fn new_menu(ui: &mut Ui<'_>, app: &mut Workspace) {
    let menu = ui
        .button("新建请求")
        .icon(Icon::Plus)
        .icon_only()
        .ghost()
        .tooltip("新建请求 · 选择协议")
        .response();
    ui.dropdown_menu(&menu).children(|ui| {
        for (p, name) in Protocol::ALL {
            let icon = match p {
                Protocol::Http => Icon::Globe,
                Protocol::GraphQL => Icon::Diagram,
                Protocol::WebSocket => Icon::ArrowLeftRight,
                Protocol::Grpc => Icon::Server,
                Protocol::Mqtt => Icon::Wifi,
            };
            if ui.menu_item(name).icon(icon).clicked() {
                app.view = View::Collection;
                app.open(Source::New);
                let tab = app.tab_mut();
                tab.draft.set_protocol(p);
                if p != Protocol::Http {
                    tab.editor = Editor::Body;
                }
            }
        }
        ui.menu_separator();
        if ui.menu_item("导入 cURL…").icon(Icon::Clipboard).clicked() {
            ui.open_dialog("import");
        }
    });
}

/// The frame every window shares: a transparent margin, then the shell with the window's own
/// rounded corners. A maximized window, or one opened without corners, fills the window instead.
pub fn window_shell(ui: &mut Ui<'_>, corners: bool, body: impl FnOnce(&mut Ui<'_>)) {
    let t = ui.theme();
    let framed = corners && !ui.window_maximized();
    ui.column()
        .fill()
        .p(if framed { FRAME } else { 0. })
        .children(|ui| {
            ui.column()
                .fill()
                .rounded(if framed { t.radius_lg + 4. } else { 0. })
                .bg(t.background)
                .border(1, t.border)
                .when(framed, |s| s.shadow(16, 5, t.shadow))
                .overflow_hidden()
                .children(body);
        });
}

impl App for Workspace {
    fn close_requested(&mut self, window: cpui::Window) -> bool {
        if window != cpui::Window::MAIN {
            return true;
        }
        if self.busy() {
            return false;
        }
        self.confirm_exit = self.runner.running()
            || self.environments_changed()
            || (0..self.tabs.len()).any(|i| self.dirty(i));
        !self.confirm_exit
    }
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.apply_settings(ui);
        if ui.window() == settings_window() {
            settings::show(ui, self);
            return;
        }
        self.receive(ui);
        response::receive_export(ui, self);
        let width = ui.window_size().0;
        if std::mem::take(&mut self.confirm_exit) {
            ui.open_dialog("exit");
        }
        if shortcut(ui, Shortcut::command(',')) {
            self.open_settings(ui);
        }
        let busy = self.busy();
        let corners = self.settings.window_corners;
        window_shell(ui, corners, |ui| self.shell(ui, width, busy));
        self.dialogs(ui);
    }
}

impl Workspace {
    /// The main window: the left panel with the activity bar and the side panel, then the tab
    /// strip above the card holding the open view.
    fn shell(&mut self, ui: &mut Ui<'_>, width: f32, busy: bool) {
        let t = ui.theme();
        let rail = rail::island_width(&self.settings);
        let panel = if self.sidebar {
            sidebar::width(width, &self.settings)
        } else {
            0.
        };
        ui.row().fill().disabled(busy).children(|ui| {
            ui.column()
                .w(rail + panel + FRAME * 2.)
                .h_fill()
                .p(FRAME)
                .children(|ui| {
                    ui.column()
                        .fill()
                        .rounded(t.radius_lg)
                        .bg(t.surface)
                        .border(1, t.border)
                        .shadow(8, 2, t.shadow)
                        .overflow_hidden()
                        .children(|ui| {
                            ui.row()
                                .w_fill()
                                .h(chrome::HEIGHT)
                                .pl(6)
                                .pr(6)
                                .gap(6)
                                .items_center()
                                .drag_window()
                                .children(|ui| {
                                    // The buttons keep the spacing they have among themselves.
                                    ui.row().items_center().children(|ui| {
                                        #[cfg(target_os = "macos")]
                                        chrome::buttons(ui);
                                    });
                                    if self.sidebar {
                                        chrome::workspace(ui, self);
                                    }
                                });
                            ui.row().fill().children(|ui| {
                                rail::show(ui, self);
                                if self.sidebar {
                                    ui.column().w(panel).h_fill().children(|ui| {
                                        sidebar::show(ui, self);
                                    });
                                }
                            });
                        });
                });
            ui.column()
                .fill()
                .pt(FRAME)
                .pr(FRAME)
                .pb(FRAME)
                .pl(if self.sidebar { 0. } else { FRAME })
                .children(|ui| {
                    self.tab_bar(ui);
                    ui.column()
                        .fill()
                        .rounded(t.radius_lg)
                        .bg(t.surface)
                        .border(1, t.border)
                        .shadow(8, 2, t.shadow)
                        .overflow_hidden()
                        .children(|ui| match self.view {
                            View::Runner => runner::show(ui, self),
                            View::Capture => tools::capture(ui, self),
                            View::Environments => tools::environments(ui, self),
                            _ => self.workbench(ui),
                        });
                });
        });
    }

    fn workbench(&mut self, ui: &mut Ui<'_>) {
        let id = self.tab().id;
        ui.key(id, |ui| {
            self.address(ui);
            // The response sits beside the request only while the card is wide enough for both.
            let scale = ui.theme().font_size / 14.;
            let side = self.settings.response_position == ResponsePosition::Right
                && ui.available_width() >= SIDE_MIN * scale;
            let mut size = if side { self.side_split } else { self.split };
            let min = if self.tab().draft.protocol.live()
                || matches!(
                    self.tab().draft.body,
                    Body::Form | Body::Multipart | Body::File
                )
                || matches!(self.tab().editor, Editor::Auth | Editor::Settings)
            {
                230
            } else {
                175
            };
            if side {
                // The request keeps the width it is given, and the response takes the rest.
                ui.resizable(&mut size)
                    .min(300. * scale)
                    .min_rest(420.)
                    .first(|ui| self.request_pane(ui, true))
                    .second(|ui| self.response_pane(ui, true));
                self.side_split = size;
            } else {
                ui.resizable(&mut size)
                    .vertical()
                    .min(min)
                    .min_rest(155)
                    .first(|ui| self.request_pane(ui, false))
                    .second(|ui| self.response_pane(ui, false));
                self.split = size;
            }
        });
    }

    fn request_pane(&mut self, ui: &mut Ui<'_>, side: bool) {
        ui.column()
            .fill()
            .px(20)
            .pt(if side { 14 } else { 10 })
            .pb(14)
            .gap(12)
            .disabled(
                self.tab().sending()
                    || (self.tab().draft.subscription() && self.tab().session.active()),
            )
            .children(|ui| {
                if self.tab().draft.protocol.live() {
                    streaming::editor(ui, self);
                } else if editor::show(ui, self.tab_mut()) {
                    self.discover_schema(ui.waker());
                }
            });
    }

    fn response_pane(&mut self, ui: &mut Ui<'_>, side: bool) {
        ui.column().fill().px(20).py(14).gap(12).children(|ui| {
            if self.tab().draft.protocol.live() || self.tab().draft.subscription() {
                streaming::messages(ui, self, side);
            } else {
                response::show(ui, self, side);
            }
        });
    }
}
