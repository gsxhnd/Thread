use super::small_button;
use cpui::{IconName as Icon, Ui};
use zerda_core::model::{Check, CheckKind};
use zerda_net::checks::Outcome;

pub fn editor(ui: &mut Ui<'_>, checks: &mut Vec<Check>) {
    let t = ui.theme();
    ui.row().w_fill().items_center().gap(10).children(|ui| {
        if ui.button("添加断言").small().icon(Icon::Plus).clicked() {
            checks.push(Check {
                expected: "200".into(),
                ..Default::default()
            });
        }
        ui.text("发送后逐项检查，全部满足才通过").text_sm().muted();
    });
    if checks.is_empty() {
        ui.text("可验证状态码、耗时、正文、响应头或 JSON 字段。")
            .muted();
        return;
    }
    let mut remove = None;
    ui.list(checks.len())
        .fill()
        .row_height(t.control_height + 9.)
        .show(|ui, i| {
            let check = &mut checks[i];
            ui.row().fill().gap(8).items_center().children(|ui| {
                if ui
                    .select(
                        &mut check.kind,
                        &[
                            (CheckKind::Status, "状态码等于"),
                            (CheckKind::MaxTime, "耗时上限 (ms)"),
                            (CheckKind::Contains, "正文包含"),
                            (CheckKind::Header, "响应头包含"),
                            (CheckKind::Json, "JSON 等于"),
                        ],
                    )
                    .w(if t.font_size > 15. { 166 } else { 145 })
                    .changed()
                {
                    check.key.clear();
                    check.expected.clear();
                }
                let hint = match check.kind {
                    CheckKind::Header => {
                        ui.text_input(&mut check.key)
                            .mono()
                            .w_fill()
                            .placeholder("Content-Type");
                        "application/json"
                    }
                    CheckKind::Json => {
                        let r = ui
                            .text_input(&mut check.key)
                            .mono()
                            .w_fill()
                            .placeholder("/items/0/id")
                            .response();
                        ui.tooltip(&r, "JSON Pointer · 留空匹配整个 JSON，字符串可以加双引号");
                        "预期值或 {{变量}}"
                    }
                    CheckKind::Status => "200",
                    CheckKind::MaxTime => "1000",
                    CheckKind::Contains => "查找文本或 {{变量}}",
                };
                ui.text_input(&mut check.expected)
                    .w_fill()
                    .mono()
                    .placeholder(hint);
                if small_button(ui, "移除断言", Icon::Close) {
                    remove = Some(i);
                }
            });
        });
    if let Some(i) = remove {
        checks.remove(i);
    }
}

pub fn results(ui: &mut Ui<'_>, checks: &[Outcome]) {
    let t = ui.theme();
    ui.list(checks.len())
        .fill()
        .row_height(t.font_size * 2. + 28.)
        .show(|ui, i| {
            let result = &checks[i];
            let color = if result.failure.is_none() {
                t.success
            } else {
                t.danger
            };
            ui.row()
                .fill()
                .gap(10)
                .px(10)
                .items_center()
                .children(|ui| {
                    super::theme::dot(ui, color);
                    ui.text(if result.failure.is_none() {
                        "通过"
                    } else {
                        "失败"
                    })
                    .text_color(color)
                    .font_semibold();
                    ui.column().w_fill().gap(3).children(|ui| {
                        let r = ui.text(&result.label).w_fill().truncate().response();
                        ui.tooltip(&r, &result.label);
                        if let Some(e) = &result.failure {
                            ui.text(e).text_sm().muted().w_fill().truncate();
                        }
                    });
                });
        });
}
