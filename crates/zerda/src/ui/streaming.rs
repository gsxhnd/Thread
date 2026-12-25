use super::{editor as request, small_button};
use crate::app::{Editor, Workspace};
use cpui::{FileDialog, IconName as Icon, Ui};
use zerda_core::model::Protocol;

pub fn editor(ui: &mut Ui<'_>, app: &mut Workspace) {
    let mut discover = false;
    let vars = &app.environments[app.environment].vars;
    let tab = &mut app.tabs[app.active];
    let d = &mut tab.draft;
    let active = tab.session.active();
    let ready = tab.session.ready;
    let mqtt = d.protocol == Protocol::Mqtt;
    let grpc = d.protocol == Protocol::Grpc;
    super::theme::sections(
        ui,
        &mut tab.editor,
        &[
            (
                Editor::Body,
                Icon::Terminal,
                if grpc { "调用参数" } else { "消息" },
                0,
            ),
            (
                Editor::Headers,
                Icon::Settings,
                if mqtt {
                    "连接设置"
                } else if grpc {
                    "Metadata"
                } else {
                    "握手请求头"
                },
                0,
            ),
        ],
    );
    if tab.editor == Editor::Headers {
        ui.column().fill().gap(8).disabled(active).children(|ui| {
            if mqtt {
                ui.row().w_fill().gap(10).items_center().children(|ui| {
                    ui.text_input(&mut d.connection.client_id)
                        .w_fill()
                        .placeholder("Client ID（留空自动生成）");
                    ui.switch(&mut d.connection.v5, "MQTT 5.0");
                });
                request::credentials(ui, d);
            } else {
                request::fields(ui, &mut d.headers, "名称", "值");
            }
        });
        return;
    }
    tab.editor = Editor::Body;
    let config = &mut d.connection;
    if mqtt {
        ui.row().w_fill().gap(6).items_center().children(|ui| {
            ui.text_input(&mut config.topic)
                .w_fill()
                .placeholder("Topic");
            ui.select(&mut config.qos, &[(0, "QoS 0"), (1, "QoS 1"), (2, "QoS 2")])
                .w(100);
            ui.checkbox(&mut config.retain, "保留");
        });
    } else if grpc {
        ui.row().w_fill().gap(6).disabled(active).children(|ui| {
            let key = ("proto", tab.id);
            if let Some(file) = ui.file_dialog_result(key).and_then(|p| p.first()) {
                config.proto = file.display().to_string();
                tab.session.definition = None;
            }
            if ui
                .text_input(&mut config.proto)
                .w_fill()
                .placeholder(".proto 路径，留空使用服务反射")
                .clearable()
                .changed()
            {
                tab.session.definition = None;
            }
            if small_button(ui, "选择 .proto", Icon::FolderOpen) {
                ui.show_file_dialog(key, FileDialog::open_file().filter("Protobuf", &["proto"]));
            }
            if ui
                .button(if config.proto.is_empty() {
                    "服务反射"
                } else {
                    "加载"
                })
                .clicked()
            {
                discover = true;
            }
        });
        if let Some(def) = &tab.session.definition {
            ui.row().w_fill().gap(8).disabled(active).children(|ui| {
                let choices: Vec<_> = def
                    .services
                    .iter()
                    .map(|s| (s.name.clone(), &s.name))
                    .collect();
                if !choices.iter().any(|(name, _)| *name == config.service)
                    && let Some((first, _)) = choices.first()
                {
                    config.service.clone_from(first);
                }
                ui.select(&mut config.service, &choices).w_fill();
                if let Some(service) = def.services.iter().find(|s| s.name == config.service) {
                    let methods: Vec<_> = service
                        .methods
                        .iter()
                        .map(|m| (m.name.clone(), &m.name))
                        .collect();
                    if !methods.iter().any(|(name, _)| *name == config.rpc)
                        && let Some((first, _)) = methods.first()
                    {
                        config.rpc.clone_from(first);
                    }
                    ui.select(&mut config.rpc, &methods).w_fill();
                    if small_button(ui, "填入消息模板", Icon::Braces)
                        && let Some(m) = service.methods.iter().find(|m| m.name == config.rpc)
                    {
                        d.content.clone_from(&m.request_template);
                    }
                }
            });
        }
    }
    ui.textarea(&mut d.content)
        .w_fill()
        .h_fill()
        .mono()
        .placeholder(if grpc {
            "JSON 请求消息"
        } else {
            "输入要发送的消息"
        });
    ui.row().w_fill().gap(8).items_center().children(|ui| {
        if mqtt {
            for (subscribe, label) in [(true, "订阅"), (false, "取消订阅")] {
                if ui.button(label).disabled(!ready).clicked()
                    && let Err(e) = tab.session.subscribe(d, vars, subscribe)
                {
                    ui.toast(e).danger();
                }
            }
        } else if !grpc {
            ui.checkbox(&mut d.connection.binary, "Base64 二进制");
            ui.checkbox(&mut d.connection.reconnect, "自动重连")
                .disabled(active);
        } else if ready
            && ui.button("结束写入").clicked()
            && let Err(e) = tab.session.finish_stream()
        {
            ui.toast(e).danger();
        }
        ui.spacer();
        if (!grpc || ready)
            && ui
                .button(if mqtt { "发布" } else { "发送消息" })
                .icon(Icon::Send)
                .disabled(!ready)
                .clicked()
            && let Err(e) = tab.session.send(d, vars)
        {
            ui.toast(e).danger();
        }
    });
    if discover {
        app.connect(ui, true);
    }
}

pub fn messages(ui: &mut Ui<'_>, app: &mut Workspace, side: bool) {
    let (settings, sidebar) = (&mut app.settings, &mut app.sidebar);
    let session = &mut app.tabs[app.active].session;
    let (ready, active, loading) = (session.ready, session.active(), session.loading());
    let mut clear = false;
    super::header(
        ui,
        |ui| {
            let muted = ui.theme().muted_foreground;
            ui.icon(Icon::List).size(16).text_color(muted);
            ui.text("会话日志").font_semibold();
            if ready {
                ui.badge("已连接").success();
            } else if active {
                ui.badge(if loading { "处理中" } else { "进行中" })
                    .primary();
            }
        },
        |ui| {
            if small_button(ui, "复制日志", Icon::Copy) {
                ui.copy_text(&session.log);
            }
            if small_button(ui, "清空日志", Icon::Trash) {
                clear = true;
            }
            super::position_button(ui, settings, sidebar, side);
        },
    );
    if clear {
        session.log.clear();
    }
    ui.textarea(&mut session.log)
        .w_fill()
        .h_fill()
        .read_only()
        .mono()
        .placeholder("连接状态和收发消息会显示在这里");
}
