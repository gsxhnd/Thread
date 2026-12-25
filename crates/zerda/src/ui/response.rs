use super::{SEND_KEYS, small_button};
use crate::app::{Preview, Workspace};
use cpui::{FileDialog, FileDialogOutcome, IconName as Icon, Ui};

const SAVE_BODY: &str = "save-response";

pub fn receive_export(ui: &mut Ui<'_>, app: &mut Workspace) {
    let Some(outcome) = ui.file_dialog_outcome(SAVE_BODY) else {
        return;
    };
    let Some(bytes) = app.pending_export.take() else {
        return;
    };
    match outcome {
        FileDialogOutcome::Chosen([path]) => app.export_body(ui, path.clone(), bytes),
        FileDialogOutcome::Unavailable => {
            ui.toast("无法打开保存对话框").danger();
        }
        _ => {}
    }
}

pub fn show(ui: &mut Ui<'_>, app: &mut Workspace, side: bool) {
    let t = ui.theme();
    // What the pane is wide enough for, without the padding around it.
    let width = ui.available_width() - 40.;
    let short = width < 620.;
    let narrow = width < 480.;
    let (settings, sidebar) = (&mut app.settings, &mut app.sidebar);
    let tab = &mut app.tabs[app.active];
    let result = tab
        .response
        .and_then(|i| app.history.get_mut(i))
        .map(|item| &mut item.result);
    let mut copy = false;
    let mut export = false;
    let checks = tab.preview == Preview::Checks;
    let headers = tab.preview == Preview::Headers;
    super::header(
        ui,
        |ui| {
            if !short || !matches!(result, Some(Ok(_))) {
                ui.icon(Icon::Inbox).size(17).text_color(t.muted_foreground);
                ui.text("响应").font_semibold();
            }
            if let Some(Ok(reply)) = &result {
                ui.segmented(&mut tab.preview).small().children(|group| {
                    group.item(
                        Preview::Body,
                        if reply.pretty.is_some() {
                            "JSON"
                        } else {
                            "正文"
                        },
                    );
                    group.item(Preview::Headers, "响应头");
                    if reply.pretty.is_some() {
                        group.item(Preview::Raw, "原文");
                    }
                    if !reply.checks.is_empty() {
                        let passed = reply.checks.iter().filter(|c| c.failure.is_none()).count();
                        group.item(
                            Preview::Checks,
                            format!("断言 {passed}/{}", reply.checks.len()),
                        );
                    }
                });
            }
        },
        |ui| {
            if let Some(Ok(reply)) = &result {
                let color = if reply.status.is_success() {
                    t.success
                } else if reply.status.is_redirection() {
                    t.warning
                } else {
                    t.danger
                };
                ui.row()
                    .gap(6)
                    .items_center()
                    .h(24)
                    .px(9)
                    .rounded_full()
                    .bg(t.surface.mix(color, 0.11))
                    .children(|ui| {
                        super::theme::dot(ui, color);
                        let status = if short {
                            reply.status.as_u16().to_string()
                        } else {
                            reply.status.to_string()
                        };
                        let status = if reply.redirects == 0 {
                            status
                        } else {
                            format!("↪{} · {status}", reply.redirects)
                        };
                        let r = ui
                            .text(status)
                            .text_sm()
                            .font_semibold()
                            .text_color(color)
                            .response();
                        ui.tooltip(
                            &r,
                            format_args!(
                                "{} · {} ms · {} B · {} 次跳转",
                                reply.status,
                                reply.elapsed.as_millis(),
                                reply.bytes,
                                reply.redirects
                            ),
                        );
                    });
                if !narrow || reply.checks.is_empty() {
                    ui.row().gap(5).items_center().children(|ui| {
                        if !short {
                            ui.icon(Icon::Clock).size(14).text_color(t.muted_foreground);
                        }
                        ui.text(format_args!("{} ms", reply.elapsed.as_millis()))
                            .mono()
                            .muted()
                            .text_sm();
                    });
                }
                if reply.truncated {
                    ui.badge("已截断").warning().tooltip("仅显示前 512 KiB");
                } else if !short {
                    ui.row().gap(5).items_center().children(|ui| {
                        ui.icon(Icon::Database)
                            .size(14)
                            .text_color(t.muted_foreground);
                        ui.text(format_args!("{} B", reply.bytes))
                            .mono()
                            .muted()
                            .text_sm();
                    });
                }
                if !checks && (reply.binary.is_none() || headers) {
                    copy = small_button(ui, "复制内容", Icon::Copy);
                }
                export = ui
                    .button("保存响应正文")
                    .icon(Icon::Download)
                    .icon_only()
                    .small()
                    .ghost()
                    .disabled(reply.truncated)
                    .tooltip(if reply.truncated {
                        "响应已截断，无法保存完整正文"
                    } else {
                        "保存响应正文"
                    })
                    .clicked();
            }
            super::position_button(ui, settings, sidebar, side);
        },
    );
    match result {
        Some(Ok(reply)) => {
            if export && let Some(body) = reply.complete_body() {
                app.pending_export = Some(body.to_vec());
                let name = if reply.pretty.is_some() {
                    "response.json"
                } else if reply.binary.is_some() {
                    "response.bin"
                } else {
                    "response.txt"
                };
                ui.show_file_dialog(
                    SAVE_BODY,
                    FileDialog::save_file()
                        .file_name(name)
                        .title("保存响应正文"),
                );
            }
            if tab.preview == Preview::Body && reply.binary.is_some() {
                ui.column().fill().gap(8).center().children(|ui| {
                    ui.icon(Icon::File).size(24).text_color(t.muted_foreground);
                    ui.text(format_args!("二进制响应 · {} B", reply.bytes))
                        .font_semibold();
                    ui.text("点击下载按钮保存原始字节").muted().text_sm();
                });
                return;
            }
            let pretty = tab.preview == Preview::Body && reply.pretty.is_some();
            let text = match tab.preview {
                Preview::Checks => return super::checks::results(ui, &reply.checks),
                Preview::Headers => &mut reply.headers,
                Preview::Raw => &mut reply.text,
                Preview::Body => reply.pretty.as_mut().unwrap_or(&mut reply.text),
            };
            if copy {
                ui.copy_text(&text);
                ui.toast("已复制").success();
            }
            ui.key(tab.preview, |ui| {
                if text.is_empty() {
                    ui.text("无内容").muted();
                } else if pretty {
                    let lines: Vec<_> = text.lines().collect();
                    ui.column()
                        .fill()
                        .rounded(t.radius)
                        .bg(super::theme::quiet(t))
                        .py(12)
                        .children(|ui| {
                            ui.list(lines.len())
                                .row_height(t.font_size + 10.)
                                .fill()
                                .show(|ui, i| {
                                    ui.row().fill().px(9).gap(12).items_center().children(|ui| {
                                        ui.text(i + 1)
                                            .w(32)
                                            .mono()
                                            .text_sm()
                                            .text_align(cpui::Align::End)
                                            .muted();
                                        let line = lines[i];
                                        ui.rich_text::<()>(|text| {
                                            let value =
                                                if let Some((key, v)) = line.split_once("\": ") {
                                                    text.text(format_args!("{key}\": "))
                                                        .mono()
                                                        .text_color(super::theme::method_color(
                                                            t, "PUT",
                                                        ));
                                                    v
                                                } else {
                                                    line
                                                };
                                            let color = match value.trim_start().as_bytes().first()
                                            {
                                                Some(b'"') => t.success,
                                                Some(b'0'..=b'9' | b'-' | b't' | b'f' | b'n') => {
                                                    t.warning
                                                }
                                                _ => t.foreground,
                                            };
                                            text.text(value).mono().text_color(color);
                                        })
                                        .selectable()
                                        .w_fill()
                                        .truncate();
                                    });
                                });
                        });
                } else {
                    ui.textarea(text).read_only().mono().w_fill().h_fill();
                }
            });
        }
        Some(Err(e)) => {
            ui.scroll().fill().children(|ui| {
                ui.alert(e).danger();
            });
        }
        None => {
            ui.column().fill().center().gap(10).children(|ui| {
                if tab.sending() {
                    ui.spinner().size(24);
                    ui.text("等待服务器响应…").muted();
                } else {
                    let roomy = ui.window_size().1 > 600.
                        && width > 260.
                        && (side || app.split < ui.window_size().1 - 320.);
                    if roomy {
                        super::art::flight(ui);
                    }
                    ui.text("发送请求，查看响应")
                        .font_semibold()
                        .text_size(t.font_size + 1.);
                    ui.row().gap(7).items_center().children(|ui| {
                        ui.text("点击发送或按").text_sm().muted();
                        ui.kbd(SEND_KEYS);
                    });
                }
            });
        }
    }
}
