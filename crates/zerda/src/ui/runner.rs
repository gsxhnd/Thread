use super::{small_button, theme, tools};
use crate::app::{Source, View, Workspace};
use cpui::{IconName as Icon, Ui};

pub fn show(ui: &mut Ui<'_>, app: &mut Workspace) {
    let t = ui.theme();
    let compact = ui.window_size().0 < 960. && app.sidebar;
    let runner = &mut app.runner;
    let active = runner.running();
    let selected = runner.rows.iter().filter(|r| r.selected).count();
    let mut open = None;
    let mut passed = 0;
    let mut failed = 0;
    for result in runner.rows.iter().filter_map(|r| r.result.as_ref()) {
        if result.passed {
            passed += 1;
        } else {
            failed += 1;
        }
    }
    ui.column().fill().p(20).gap(16).children(|ui| {
        ui.row().w_fill().gap(10).items_center().children(|ui| {
            tools::title(ui, Icon::Play, "集合测试");
            ui.spacer();
            let mut group = ui
                .button("按集合勾选")
                .icon(Icon::Folders)
                .outline()
                .tooltip("按集合勾选")
                .disabled(active || runner.rows.is_empty());
            group = if compact {
                group.icon_only()
            } else {
                group.icon_end(Icon::ChevronDown)
            };
            let group_button = group.response();
            ui.dropdown_menu(&group_button).children(|ui| {
                let groups: std::collections::BTreeSet<_> =
                    runner.rows.iter().map(|r| r.draft.group.as_str()).collect();
                let mut choose = None;
                for group in groups {
                    if ui
                        .menu_item(if group.is_empty() {
                            "默认集合"
                        } else {
                            group
                        })
                        .clicked()
                    {
                        choose = Some(group.to_owned());
                    }
                }
                if let Some(group) = choose {
                    for row in &mut runner.rows {
                        row.selected = row.draft.group == group;
                    }
                }
            });
            if active {
                ui.spinner();
                if ui.button("停止").danger().icon(Icon::Stop).clicked() {
                    runner.stop();
                    ui.toast("已停止，未发送的请求已取消");
                }
            } else if ui
                .button(format_args!("运行 {selected} 项"))
                .primary()
                .icon(Icon::Play)
                .disabled(selected == 0)
                .clicked()
            {
                ui.open_dialog("run");
            }
        });
        if runner.rows.is_empty() {
            ui.column().fill().gap(10).center().children(|ui| {
                ui.icon(Icon::Folders)
                    .size(32)
                    .text_color(t.muted_foreground);
                ui.text("请先保存 HTTP 或 GraphQL 请求").font_semibold();
                ui.text("订阅和长连接不参与集合测试").muted();
            });
            return;
        }
        ui.row().w_fill().gap(14).items_center().children(|ui| {
            ui.row().gap(14).disabled(active).children(|ui| {
                let mut all = selected == runner.rows.len();
                if ui.checkbox(&mut all, "全选").changed() {
                    for row in &mut runner.rows {
                        row.selected = all;
                    }
                }
                ui.checkbox(&mut runner.stop_on_failure, "失败即停");
            });
            ui.spacer();
            if passed + failed > 0 || active {
                if !compact {
                    ui.text(format_args!("运行环境：{}", runner.environment))
                        .text_sm()
                        .muted()
                        .w(150)
                        .truncate();
                }
                ui.text(format_args!("通过 {passed}"))
                    .font_medium()
                    .text_color(t.success);
                ui.text(format_args!("失败 {failed}"))
                    .font_medium()
                    .text_color(if failed > 0 {
                        t.danger
                    } else {
                        t.muted_foreground
                    });
            } else if !compact {
                ui.text("按保存顺序执行 · 无断言时以 2xx 为通过")
                    .text_sm()
                    .muted();
            }
        });
        let height = t.control_height + 38.;
        ui.column()
            .fill()
            .rounded(t.radius)
            .border(1, t.border)
            .overflow_hidden()
            .children(|ui| {
                ui.list(runner.rows.len())
                    .row_height(height)
                    .fill()
                    .show(|ui, i| {
                        let row = &mut runner.rows[i];
                        let d = &row.draft;
                        let current = runner.current == Some(i);
                        ui.column().fill().children(|ui| {
                            ui.row()
                                .fill()
                                .px(12)
                                .gap(10)
                                .items_center()
                                .when(current, |s| s.bg(theme::tint(t)))
                                .hover(|s| s.bg(theme::quiet(t)))
                                .children(|ui| {
                                    ui.checkbox(&mut row.selected, "")
                                        .disabled(active)
                                        .aria_label(d.title());
                                    ui.row().w(53).children(|ui| theme::method(ui, d.label()));
                                    ui.column().w_fill().gap(4).children(|ui| {
                                        ui.text(d.title()).font_semibold().w_fill().truncate();
                                        ui.text(&d.url)
                                            .mono()
                                            .text_sm()
                                            .muted()
                                            .w_fill()
                                            .truncate();
                                    });
                                    if !compact {
                                        ui.text(if d.group.is_empty() {
                                            "默认集合"
                                        } else {
                                            &d.group
                                        })
                                        .muted()
                                        .w(110)
                                        .truncate();
                                        ui.text(format_args!("{} 条断言", d.checks.len()))
                                            .muted()
                                            .text_sm()
                                            .w(72);
                                    }
                                    ui.row()
                                        .w(if compact { 97 } else { 205 })
                                        .items_center()
                                        .gap(8)
                                        .children(|ui| {
                                            ui.spacer();
                                            if let Some(result) = &row.result {
                                                let color = if result.passed {
                                                    t.success
                                                } else {
                                                    t.danger
                                                };
                                                if !compact {
                                                    ui.text(&result.status)
                                                        .text_sm()
                                                        .mono()
                                                        .muted();
                                                }
                                                theme::dot(ui, color);
                                                ui.text(if result.passed {
                                                    "通过"
                                                } else {
                                                    "失败"
                                                })
                                                .font_semibold()
                                                .text_color(color);
                                                if let Some(index) = result.history
                                                    && small_button(
                                                        ui,
                                                        "查看响应和断言",
                                                        Icon::ArrowRight,
                                                    )
                                                {
                                                    open = Some(index);
                                                }
                                            } else if current {
                                                ui.spinner();
                                                ui.text("请求中").muted();
                                            } else {
                                                ui.text(if row.selected {
                                                    "待运行"
                                                } else {
                                                    "跳过"
                                                })
                                                .text_sm()
                                                .muted();
                                            }
                                        });
                                });
                            ui.row().w_fill().h(1).bg(t.border).children(|_| {});
                        });
                    });
            });
        ui.text("仅使用已保存的请求。点击结果旁的箭头查看历史响应。")
            .text_sm()
            .muted();
    });
    if let Some(index) = open {
        app.view = View::History;
        app.open(Source::History(index));
    }
}
