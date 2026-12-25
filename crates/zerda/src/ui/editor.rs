use super::small_button;
use crate::app::{Editor, Tab};
use cpui::{IconName as Icon, Ui};
use zerda_core::model::{Auth, Body, Draft, Field, Protocol};

pub fn show(ui: &mut Ui<'_>, tab: &mut Tab) -> bool {
    let mut load_schema = false;
    let d = &mut tab.draft;
    let count = |rows: &[Field]| rows.iter().filter(|f| f.active()).count();
    let tabs = [
        (Editor::Params, Icon::KeyValue, "参数", count(&d.params)),
        (Editor::Auth, Icon::Shield, "认证", 0),
        (Editor::Headers, Icon::List, "请求头", count(&d.headers)),
        (
            Editor::Body,
            Icon::Braces,
            if d.protocol == Protocol::GraphQL {
                "GraphQL"
            } else {
                "请求体"
            },
            0,
        ),
        (Editor::Checks, Icon::Flask, "断言", d.checks.len()),
        (Editor::Settings, Icon::Settings, "设置", 0),
    ];
    super::theme::sections(ui, &mut tab.editor, &tabs);
    ui.key(tab.editor, |ui| match tab.editor {
        Editor::Params => fields(ui, &mut d.params, "参数名", "参数值"),
        Editor::Headers => fields(ui, &mut d.headers, "请求头名称", "请求头值"),
        Editor::Checks => super::checks::editor(ui, &mut d.checks),
        Editor::Auth => {
            if ui
                .select(
                    &mut d.auth,
                    &[
                        (Auth::None, "无认证"),
                        (Auth::Bearer, "Bearer Token"),
                        (Auth::Basic, "Basic Auth"),
                        (Auth::ApiKey, "API Key"),
                    ],
                )
                .w(175)
                .changed()
            {
                d.token.clear();
                d.connection.password.clear();
            }
            if d.auth == Auth::Basic {
                credentials(ui, d);
            }
            if matches!(d.auth, Auth::ApiKey | Auth::Bearer) {
                ui.row().w_fill().gap(8).children(|ui| {
                    if d.auth == Auth::ApiKey {
                        ui.text_input(&mut d.api_key)
                            .placeholder("请求头名称")
                            .w(155);
                    }
                    ui.text_input(&mut d.token)
                        .password()
                        .revealable()
                        .w_fill()
                        .placeholder("填写密钥或 {{token}}");
                });
            }
            ui.text_input(&mut d.cookie)
                .password()
                .revealable()
                .w_fill()
                .placeholder("Cookie（仅本次会话）：name=value; …");
        }
        Editor::Body => {
            if d.protocol == Protocol::GraphQL {
                load_schema = graphql_editor(ui, d, tab.schema.as_ref());
            } else {
                ui.flow()
                    .w_fill()
                    .items_center()
                    .gap(8)
                    .gap_y(8)
                    .children(|ui| {
                        ui.segmented(&mut d.body).small().children(|group| {
                            for (mode, name) in [
                                (Body::None, "无"),
                                (Body::Json, "JSON"),
                                (Body::Text, "文本"),
                                (Body::Form, "表单"),
                                (Body::Multipart, "多部分"),
                                (Body::File, "文件"),
                            ] {
                                group.item(mode, name);
                            }
                        });
                        if d.body == Body::Json {
                            ui.row().w_fill().children(|ui| {
                                ui.spacer();
                                if small_button(ui, "格式化 JSON", Icon::Braces) {
                                    match serde_json::from_str::<serde_json::Value>(&d.content) {
                                        Ok(v) => d.content = format!("{v:#}"),
                                        Err(e) => {
                                            ui.toast(e).danger();
                                        }
                                    }
                                }
                            });
                        }
                    });
                ui.key(d.body, |ui| match d.body {
                    Body::None => {
                        ui.text("此请求不发送正文").muted();
                    }
                    Body::Form => fields(ui, &mut d.form, "字段名", "字段值"),
                    Body::Multipart => super::uploads::multipart(ui, d, tab.id),
                    Body::File => super::uploads::file(ui, d, tab.id),
                    _ => {
                        ui.textarea(&mut d.content)
                            .mono()
                            .h_fill()
                            .w_fill()
                            .placeholder("输入请求正文");
                    }
                });
            }
        }
        Editor::Settings => {
            ui.row().w_fill().gap(10).items_center().children(|ui| {
                ui.text("请求超时（秒）");
                ui.number_input(&mut d.timeout, 1..=300).w(120);
            });
            let disabled = matches!(d.body, Body::Multipart | Body::File) || d.subscription();
            ui.checkbox(&mut d.follow_redirects, "跟随同源重定向（最多 5 次）")
                .disabled(disabled);
            ui.text("HTTPS 校验证书，跨源跳转和文件上传保留原始响应。")
                .text_sm()
                .muted();
        }
    });
    load_schema
}

fn graphql_editor(
    ui: &mut Ui<'_>,
    d: &mut Draft,
    schema: Option<&zerda_net::graphql::GraphqlSchema>,
) -> bool {
    let mut load = false;
    let mut menu = None;
    ui.row().w_fill().items_center().gap(8).children(|ui| {
        ui.text(zerda_core::model::graphql_operation(&d.content))
            .mono()
            .muted();
        ui.spacer();
        if ui
            .button(if schema.is_some() {
                "刷新 Schema"
            } else {
                "获取 Schema"
            })
            .small()
            .icon(Icon::Diagram)
            .clicked()
        {
            load = true;
        }
        menu = Some(
            ui.button("字段补全")
                .small()
                .disabled(schema.is_none())
                .icon_end(Icon::ChevronDown)
                .response(),
        );
    });
    ui.row().fill().gap(10).children(|ui| {
        let input = ui
            .textarea(&mut d.content)
            .w_fill()
            .h_fill()
            .mono()
            .placeholder("query { … }")
            .response();
        ui.textarea(&mut d.graphql_variables)
            .w_fill()
            .h_fill()
            .mono()
            .placeholder("变量（JSON 对象）");
        if let (Some(menu), Some(schema)) = (menu, schema) {
            let offset = ui
                .text_selection(&input)
                .map_or(d.content.len(), |s| s.caret);
            let Some(before) = d.content.get(..offset) else {
                return;
            };
            ui.dropdown_menu(&menu).children(|ui| {
                let choices = zerda_net::graphql::complete_fields(schema, before);
                if choices.is_empty() {
                    ui.menu_label("当前位置没有匹配的字段");
                }
                let start = before
                    .trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '_')
                    .len();
                for field in choices {
                    if ui
                        .menu_item(format_args!("{}   {}", field.label, field.detail))
                        .clicked()
                    {
                        ui.replace_text(&input, start..offset, &field.insert);
                    }
                }
            });
        }
    });
    load
}
pub fn credentials(ui: &mut Ui<'_>, d: &mut Draft) {
    ui.row().w_fill().gap(8).children(|ui| {
        ui.text_input(&mut d.connection.username)
            .w_fill()
            .placeholder("用户名");
        ui.text_input(&mut d.connection.password)
            .w_fill()
            .password()
            .revealable()
            .placeholder("密码（不保存）");
    });
}

pub fn fields(ui: &mut Ui<'_>, fields: &mut Vec<Field>, key: &str, value: &str) {
    let t = ui.theme();
    let mut remove = None;
    let height = t.control_height + 7.;
    let size = (fields.len().min(10) + 1) as f32 * height + 35.;
    ui.column()
        .w_fill()
        .h_fill()
        .max_h(size)
        .rounded(t.radius)
        .border(1, t.border)
        .overflow_hidden()
        .children(|ui| {
            ui.row()
                .w_fill()
                .h(34)
                .px(10)
                .gap(6)
                .bg(super::theme::quiet(t))
                .items_center()
                .children(|ui| {
                    ui.column().w(22).children(|_| {});
                    ui.text(key).text_sm().font_medium().muted().w_fill();
                    ui.text(value).text_sm().font_medium().muted().w_fill();
                    ui.column().w(24).children(|_| {});
                });
            ui.list(fields.len() + 1)
                .row_height(height)
                .fill()
                .show(|ui, i| {
                    if i == fields.len() {
                        ui.row()
                            .fill()
                            .px(3)
                            .items_center()
                            .bg(t.surface)
                            .children(|ui| {
                                if ui
                                    .button(format_args!(
                                        "添加{}",
                                        key.trim_end_matches("名称").trim_end_matches('名')
                                    ))
                                    .small()
                                    .ghost()
                                    .icon(Icon::Plus)
                                    .clicked()
                                {
                                    fields.push(Field::default());
                                }
                            });
                        return;
                    }
                    let field = &mut fields[i];
                    ui.column().fill().children(|ui| {
                        ui.row().w_fill().h(1).bg(t.border).children(|_| {});
                        ui.row()
                            .fill()
                            .px(9)
                            .gap(6)
                            .items_center()
                            .hover(|s| s.bg(super::theme::quiet(t)))
                            .children(|ui| {
                                ui.checkbox(&mut field.enabled, "").aria_label("启用");
                                ui.text_input(&mut field.key)
                                    .unframed()
                                    .mono()
                                    .w_fill()
                                    .placeholder("输入名称");
                                ui.column().w(1).h_fill().bg(t.border).children(|_| {});
                                ui.text_input(&mut field.value)
                                    .unframed()
                                    .mono()
                                    .w_fill()
                                    .placeholder("输入值或 {{变量}}");
                                if small_button(ui, "移除", Icon::Close) {
                                    remove = Some(i);
                                }
                            });
                    });
                });
        });
    if let Some(i) = remove {
        fields.remove(i);
    }
}
