use super::{editor, icon_button, theme};
use crate::app::Workspace;
use cpui::{IconName as Icon, Ui};
use zerda_core::model::Environment;
pub(super) fn title(ui: &mut Ui<'_>, icon: Icon, title: &str) {
    let t = ui.theme();
    ui.row()
        .size(34, 34)
        .center()
        .rounded(t.radius)
        .bg(theme::tint(t))
        .children(|ui| {
            ui.icon(icon).size(19).text_color(theme::accent_ink(t));
        });
    ui.heading(title);
}
pub fn environments(ui: &mut Ui<'_>, app: &mut Workspace) {
    let compact = ui.window_size().0 < 940.;
    ui.column().fill().p(20).gap(16).children(|ui| {
        ui.row().w_fill().gap(10).items_center().children(|ui| {
            title(ui, Icon::Layers, "环境变量");
            if !compact && app.environments_changed() {
                ui.badge("未保存").warning();
            }
            ui.spacer();
            if ui
                .button("新建环境")
                .icon(Icon::Plus)
                .outline()
                .when(compact, |b| b.icon_only())
                .tooltip("新建环境")
                .clicked()
            {
                app.environment = app.environments.len();
                app.environments
                    .push(Environment::new(format!("环境 {}", app.environment + 1)));
            }
            if ui
                .button("保存环境")
                .primary()
                .icon(Icon::Save)
                .disabled(app.storage.is_err())
                .clicked()
            {
                ui.open_dialog("env-save");
            }
        });
        ui.row().w_fill().gap(10).items_center().children(|ui| {
            // The side panel lists the environments while it is open.
            if !app.sidebar {
                let items: Vec<_> = app
                    .environments
                    .iter()
                    .enumerate()
                    .map(|(i, e)| (i, e.name.as_str()))
                    .collect();
                ui.select(&mut app.environment, &items)
                    .w(if compact { 132 } else { 168 });
            }
            ui.text_input(&mut app.environments[app.environment].name)
                .placeholder("环境名称")
                .w_fill();
            if ui
                .button("删除环境")
                .icon_only()
                .tooltip("删除环境")
                .icon(Icon::Trash)
                .ghost()
                .disabled(app.environments.len() == 1)
                .clicked()
            {
                ui.open_dialog("env-delete");
            }
        });
        ui.text("使用 {{变量名}} 引用变量。保存后可在此工作区复用。 ")
            .text_sm()
            .muted();
        ui.key(app.environment, |ui| {
            editor::fields(
                ui,
                &mut app.environments[app.environment].vars,
                "变量名",
                "变量值",
            )
        });
    });
}

pub fn capture(ui: &mut Ui<'_>, app: &mut Workspace) {
    let t = ui.theme();
    ui.column().fill().p(20).gap(16).children(|ui| {
        let cap = &mut app.capture;
        let running = cap.active();
        ui.row().w_fill().gap(10).items_center().children(|ui| {
            title(ui, Icon::Wifi, "HTTP 抓包");
            if running {
                ui.badge("监听中").success();
            }
            ui.spacer();
            if running {
                if ui.button("停止代理").danger().icon(Icon::Stop).clicked() {
                    cap.proxy.stop();
                }
            } else if ui.button("启动代理").primary().icon(Icon::Play).clicked() {
                let _guard = app.runtime.enter();
                let waker = ui.waker();
                if let Err(e) = cap.proxy.start(move || waker.wake()) {
                    ui.toast(e).danger();
                }
            }
        });
        ui.row().w_fill().gap(8).children(|ui| {
            if ui
                .text_input(&mut cap.search)
                .w_fill()
                .icon(Icon::Search)
                .placeholder("筛选状态码、方法或路径")
                .clearable()
                .changed()
            {
                cap.selected = None;
            }
            if icon_button(ui, "清空记录", Icon::Trash) {
                cap.entries.clear();
                cap.selected = None;
            }
        });
        let rows: Vec<_> = cap
            .entries
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, e)| {
                cap.search.is_empty()
                    || e.method.contains(&cap.search)
                    || e.target.contains(&cap.search)
                    || e.status.to_string().contains(&cap.search)
            })
            .collect();
        if rows.is_empty() {
            ui.column().fill().center().gap(10).children(|ui| {
                ui.icon(Icon::Wifi).size(28).text_color(t.accent);
                ui.text(if !cap.entries.is_empty() {
                    "没有匹配的请求"
                } else if cap.active() {
                    "等待 HTTP 请求"
                } else {
                    "代理尚未启动"
                })
                .font_medium();
                if cap.entries.is_empty() {
                    ui.text("启动后，将测试客户端的 HTTP 代理设为侧栏中的地址。")
                        .muted();
                }
            });
            return;
        }
        ui.list(rows.len()).row_height(36).fill().show(|ui, i| {
            let (index, e) = rows[i];
            let (_, r) = ui
                .row()
                .fill()
                .items_center()
                .px(8)
                .rounded(t.radius_sm)
                .when(cap.selected == Some(index), |s| s.bg(t.muted))
                .hover(|s| s.bg(t.muted))
                .children_with_response(|ui| {
                    let status = ui.badge(e.status);
                    match e.status / 100 {
                        2 => {
                            status.success();
                        }
                        3 => {
                            status.warning();
                        }
                        _ => {
                            status.danger();
                        }
                    }
                    ui.row()
                        .w(66)
                        .center()
                        .children(|ui| theme::method(ui, &e.method));
                    ui.text(&e.target).mono().w_fill().truncate();
                    ui.text(format_args!("{} ms", e.elapsed.as_millis()))
                        .mono()
                        .muted()
                        .text_sm();
                });
            if r.clicked() {
                cap.selected = Some(index);
            }
        });
        if let Some(index) = cap.selected
            && let Some(entry) = cap.entries.get(index)
        {
            let mut detail = format!(
                "{} {}\n{}  ·  {} ms\n请求类型：{}\n响应类型：{}",
                entry.method,
                entry.target,
                entry.status,
                entry.elapsed.as_millis(),
                entry.request_type,
                entry.response_type
            );
            ui.textarea(&mut detail).w_fill().h(125).mono().read_only();
        }
    });
}
