use super::{SEND_KEYS, shortcut, theme};
use crate::app::{Editor, Source, Workspace};
use cpui::{IconName as Icon, Key, Shortcut, Ui};
use zerda_core::model::Protocol;
impl Workspace {
    pub(super) fn address(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        let narrow = ui.available_width() < 540.;
        let active = self.tab().session.active() || self.tab().sending();
        let subscription = self.tab().draft.subscription();
        let protocol = self.tab().draft.protocol;
        ui.row()
            .w_fill()
            .px(20)
            .pt(16)
            .gap(9)
            .items_center()
            .children(|ui| {
                let mut enter = false;
                ui.row()
                    .w_fill()
                    .h(t.control_height_lg)
                    .gap(6)
                    .px(5)
                    .items_center()
                    .rounded_full()
                    .bg(theme::quiet(t))
                    .border(1, t.border)
                    .focus_within(|s| s.border(1, t.accent))
                    .disabled(active)
                    .children(|ui| {
                        let label = if protocol == Protocol::Http {
                            self.tab().draft.method.as_str()
                        } else {
                            Protocol::ALL
                                .iter()
                                .find(|(p, _)| *p == protocol)
                                .map_or("", |(_, s)| *s)
                        };
                        let ink = theme::method_color(t, self.tab().draft.label());
                        let button = ui.with_theme(
                            cpui::Theme {
                                foreground: ink,
                                ..t
                            },
                            |ui| {
                                ui.button(label)
                                    .icon_end(Icon::ChevronDown)
                                    .ghost()
                                    .tooltip("请求方法与协议")
                                    .response()
                            },
                        );
                        ui.dropdown_menu(&button).children(|ui| {
                            ui.menu_label("HTTP");
                            for method in
                                ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"]
                            {
                                if ui.menu_item(method).clicked() {
                                    let tab = &mut self.tabs[self.active];
                                    tab.draft.set_protocol(Protocol::Http);
                                    tab.draft.method = method.into();
                                    tab.editor = Editor::Params;
                                    tab.response = None;
                                }
                            }
                            ui.menu_separator();
                            for &(p, name) in &Protocol::ALL[1..] {
                                if ui.menu_item(name).clicked() {
                                    let tab = self.tab_mut();
                                    tab.draft.set_protocol(p);
                                    tab.editor = Editor::Body;
                                    tab.session = Default::default();
                                    tab.response = None;
                                }
                            }
                        });
                        ui.column().w(1).h(20).bg(t.border).children(|_| {});
                        let hint = match protocol {
                            Protocol::WebSocket => "wss://…",
                            Protocol::Grpc => "localhost:50051",
                            Protocol::Mqtt => "mqtt://localhost:1883",
                            _ => "输入请求地址，或使用 {{baseUrl}}",
                        };
                        let url = &mut self.tab_mut().draft.url;
                        let range = url
                            .find("{{")
                            .and_then(|i| url[i..].find("}}").map(|n| i..i + n + 2));
                        let mut input = ui
                            .text_input(url)
                            .unframed()
                            .clearable()
                            .w_fill()
                            .mono()
                            .placeholder(hint);
                        if let Some(range) = range {
                            input = input.highlight(range, t.success.alpha(0.15));
                        }
                        let response = input.response();
                        enter = response.submitted();
                        if response.changed() {
                            self.tab_mut().schema = None;
                        }
                    });
                let enabled = !self.tab().draft.url.trim().is_empty();
                if active {
                    if ui
                        .button(if protocol.live() { "停止" } else { "取消" })
                        .large()
                        .danger()
                        .icon(Icon::Stop)
                        .clicked()
                    {
                        self.tab_mut().cancel();
                    }
                } else {
                    let label = match protocol {
                        Protocol::WebSocket | Protocol::Mqtt => "连接",
                        Protocol::Grpc => "调用",
                        Protocol::GraphQL if subscription => "订阅",
                        _ => "发送",
                    };
                    if ui
                        .button(label)
                        .large()
                        .primary()
                        .icon(if protocol.live() {
                            Icon::Plug
                        } else {
                            Icon::Send
                        })
                        .when(narrow, |b| b.icon_only())
                        .tooltip(format_args!("{label}   {SEND_KEYS}"))
                        .clicked()
                        || (!self.busy()
                            && enabled
                            && (enter || shortcut(ui, Shortcut::command(Key::Enter))))
                    {
                        if !enabled {
                            ui.toast("请先填写请求地址").warning();
                        } else if protocol.live() || subscription {
                            self.connect(ui, false);
                        } else {
                            self.send(ui.waker());
                        }
                    }
                }
                let can_save = enabled && self.storage.is_ok() && !self.busy();
                if ui
                    .button("保存")
                    .icon(Icon::Save)
                    .outline()
                    .large()
                    .when(narrow, |b| b.icon_only())
                    .disabled(!can_save)
                    .tooltip("保存请求")
                    .clicked()
                    || (can_save && shortcut(ui, Shortcut::command('s')))
                {
                    self.save_name = self.tab().draft.name.clone();
                    self.save_group = self.tab().draft.group.clone();
                    ui.open_dialog("save");
                }
                let menu = ui
                    .button("更多")
                    .icon(Icon::More)
                    .icon_only()
                    .tooltip("更多")
                    .ghost()
                    .response();
                ui.dropdown_menu(&menu).children(|ui| {
                    if ui.menu_item("导入 cURL…").icon(Icon::Clipboard).clicked() {
                        ui.open_dialog("import");
                    }
                    if ui.menu_item("复制为新请求").icon(Icon::Copy).clicked() {
                        let draft = self.tab().draft.clone();
                        self.open(Source::New);
                        self.tab_mut().draft = draft;
                    }
                    if !protocol.live()
                        && !subscription
                        && ui.menu_item("复制 cURL").icon(Icon::Code).clicked()
                    {
                        match zerda_net::http::curl(
                            &self.client,
                            &self.tab().draft,
                            &self.environments[self.environment].vars,
                        ) {
                            Ok(code) => {
                                ui.copy_text(code);
                                ui.toast("已复制单次请求，包含解析后的参数和鉴权信息");
                            }
                            Err(e) => {
                                ui.toast(e).danger();
                            }
                        }
                    }
                    if matches!(self.tab().source, Source::Saved(_))
                        && ui.menu_item("从集合中删除").icon(Icon::Trash).clicked()
                    {
                        ui.open_dialog("delete");
                    }
                });
            });
    }
}
