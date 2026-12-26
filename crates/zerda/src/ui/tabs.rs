use super::{chrome, new_menu, rail, shortcut, sidebar, small_button, theme};
use crate::app::{Source, View, Workspace};
use cpui::{IconName as Icon, Shortcut, Ui};

impl Workspace {
    pub(super) fn tab_bar(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        let width = ui.window_size().0;
        let left = rail::island_width(&self.settings)
            + if self.sidebar {
                sidebar::width(width, &self.settings)
            } else {
                0.
            };
        let right = if cfg!(target_os = "macos") { 0. } else { 100. };
        let compact = width - left - right < 620.;
        let tab_width = if compact { 160. } else { 182. };
        // Keep a free drag region even when every visible tab slot is occupied.
        let count = (((width - left - right - 260.) / (tab_width + 4.)) as usize).max(1);
        let start = self.active.saturating_sub(count - 1);
        let end = (start + count).min(self.tabs.len());
        let mut select = None;
        let mut close = None;
        let tool = matches!(self.view, View::Capture | View::Environments | View::Runner);
        ui.row()
            .w_fill()
            .h(chrome::HEIGHT)
            .pr(2)
            .gap(5)
            .items_center()
            .drag_window()
            .children(|ui| {
                if !self.sidebar && small_button(ui, "展开侧栏", Icon::SidebarCollapsed) {
                    self.sidebar = true;
                }
                for i in start..end {
                    let tab = &self.tabs[i];
                    let selected = i == self.active && !tool;
                    let (_, r) = ui
                        .row()
                        .w(tab_width)
                        .h(t.control_height)
                        .rounded(t.radius)
                        .gap(8)
                        .pl(12)
                        .pr(4)
                        .items_center()
                        .when(selected, |s| {
                            s.bg(t.surface).border(1, t.border).shadow(6, 1, t.shadow)
                        })
                        .hover(|s| s.bg(if selected { t.surface } else { t.muted }))
                        .children_with_response(|ui| {
                            if tab.sending() || (tab.session.active() && !tab.session.ready) {
                                ui.spinner().size(14);
                            } else {
                                theme::method(ui, tab.draft.label());
                            }
                            ui.text(tab.label())
                                .font_medium()
                                .text_color(if selected {
                                    t.foreground
                                } else {
                                    t.muted_foreground
                                })
                                .w_fill()
                                .truncate();
                            if self.dirty(i) || tab.session.ready {
                                theme::dot(
                                    ui,
                                    if tab.session.ready {
                                        t.success
                                    } else {
                                        t.accent
                                    },
                                );
                            }
                            if small_button(ui, "关闭标签", Icon::Close) {
                                close = Some(i);
                            }
                        });
                    if r.clicked() {
                        select = Some(i);
                    }
                    if r.middle_clicked() {
                        close = Some(i);
                    }
                }
                if self.tabs.len() > count {
                    let menu = ui
                        .button("所有标签")
                        .icon(Icon::ChevronDown)
                        .icon_only()
                        .tooltip("所有标签")
                        .ghost()
                        .response();
                    ui.dropdown_menu(&menu).children(|ui| {
                        for (i, tab) in self.tabs.iter().enumerate() {
                            if ui.menu_item(tab.label()).clicked() {
                                select = Some(i);
                            }
                        }
                    });
                }
                new_menu(ui, self);
                if shortcut(ui, Shortcut::command('n')) {
                    self.view = View::Collection;
                    self.open(Source::New);
                }
                if shortcut(ui, Shortcut::command('i')) && !self.busy() {
                    ui.open_dialog("import");
                }
                ui.spacer();
                if self.busy() {
                    ui.spinner();
                }
                if let Err(err) = &self.storage {
                    ui.badge("只读").danger().tooltip(err);
                }
                let name = &self.environments[self.environment].name;
                let (_, menu) = ui
                    .row()
                    .h(t.control_height)
                    .gap(8)
                    .px(10)
                    .items_center()
                    .rounded(t.radius)
                    .hover(|s| s.bg(t.muted))
                    .children_with_response(|ui| {
                        theme::dot(ui, t.success);
                        if !compact || cfg!(target_os = "macos") {
                            ui.text(if name.is_empty() {
                                "未命名"
                            } else {
                                name.as_str()
                            })
                            .font_medium()
                            .truncate()
                            .w(if compact { 70 } else { 88 });
                        } else {
                            ui.icon(Icon::Layers).size(16);
                        }
                        ui.icon(Icon::ChevronDown)
                            .size(13)
                            .text_color(t.muted_foreground);
                    });
                ui.tooltip(&menu, format_args!("当前环境：{name}"));
                ui.dropdown_menu(&menu).children(|ui| {
                    for (i, env) in self.environments.iter().enumerate() {
                        if ui.menu_item(&env.name).clicked() {
                            self.environment = i;
                        }
                    }
                    ui.menu_separator();
                    if ui.menu_item("管理环境").clicked() {
                        self.view = View::Environments;
                    }
                });
                #[cfg(not(target_os = "macos"))]
                chrome::buttons(ui);
            });
        if let Some(i) = select {
            self.active = i;
            if tool {
                self.view = View::Collection;
            }
        }
        if !tool && !self.busy() && shortcut(ui, Shortcut::command('w')) {
            close = Some(self.active);
        }
        if let Some(i) = close {
            if self.dirty(i) || self.tabs[i].session.active() || self.tabs[i].sending() {
                self.closing = i;
                ui.open_dialog("discard");
            } else {
                self.close(i);
            }
        }
    }
}
