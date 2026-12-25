use super::small_button;
use cpui::{FileDialog, IconName as Icon, Ui};
use std::path::Path;
use zerda_core::model::{Draft, Field, Upload};

pub fn file(ui: &mut Ui<'_>, d: &mut Draft, id: u64) {
    let picker = ("binary", id);
    if let Some([path]) = ui.file_dialog_result(picker) {
        d.file = Some(path.clone());
    }
    ui.row().w_fill().items_center().gap(10).children(|ui| {
        if ui.button("选择文件").icon(Icon::Paperclip).clicked() {
            ui.show_file_dialog(picker, FileDialog::open_file());
        }
        filename(ui, d.file.as_deref());
        if d.file.is_some() && small_button(ui, "移除文件", Icon::Close) {
            d.file = None;
        }
    });
    ui.text("直接发送文件内容。默认类型为 application/octet-stream，可在请求头覆盖。")
        .text_sm()
        .muted();
}

fn filename(ui: &mut Ui<'_>, path: Option<&Path>) {
    if let Some(path) = path {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let response = ui.text(name).w_fill().truncate().response();
        ui.tooltip(&response, path.display());
    } else {
        ui.text("未选择文件").muted().w_fill();
    }
}

pub fn multipart(ui: &mut Ui<'_>, d: &mut Draft, id: u64) {
    let picker = ("files", id);
    if let Some(paths) = ui.file_dialog_result(picker) {
        d.uploads.extend(paths.iter().map(|p| Upload {
            key: "file".into(),
            path: Some(p.clone()),
        }));
    }
    let mut remove = None;
    let height = ui.theme().control_height + 8.;
    let t = ui.theme();
    ui.column()
        .fill()
        .rounded(t.radius)
        .border(1, t.border)
        .overflow_hidden()
        .children(|ui| {
            ui.row()
                .w_fill()
                .px(8)
                .py(4)
                .gap(8)
                .bg(super::theme::quiet(t))
                .items_center()
                .children(|ui| {
                    if ui
                        .button("添加文件")
                        .small()
                        .ghost()
                        .icon(Icon::Paperclip)
                        .clicked()
                    {
                        ui.show_file_dialog(picker, FileDialog::open_files().title("添加上传文件"));
                    }
                    if ui
                        .button("文本字段")
                        .small()
                        .ghost()
                        .icon(Icon::Plus)
                        .clicked()
                    {
                        d.form.push(Field::default());
                    }
                    ui.spacer();
                    ui.text("multipart/form-data").mono().text_sm().muted();
                });
            let files = d.uploads.len();
            ui.list(files + d.form.len())
                .row_height(height)
                .fill()
                .show(|ui, i| {
                    ui.row().fill().px(8).gap(8).items_center().children(|ui| {
                        if let Some(upload) = d.uploads.get_mut(i) {
                            let key = ("replace", id, i);
                            if let Some([path]) = ui.file_dialog_result(key) {
                                upload.path = Some(path.clone());
                            }
                            if small_button(ui, "选择文件", Icon::Paperclip) {
                                ui.show_file_dialog(key, FileDialog::open_file());
                            }
                            ui.text_input(&mut upload.key)
                                .mono()
                                .w_fill()
                                .placeholder("文件字段名");
                            filename(ui, upload.path.as_deref());
                        } else {
                            let field = &mut d.form[i - files];
                            ui.checkbox(&mut field.enabled, "").aria_label("启用");
                            ui.text_input(&mut field.key)
                                .mono()
                                .w_fill()
                                .placeholder("文本字段名");
                            ui.text_input(&mut field.value)
                                .w_fill()
                                .placeholder("输入值或 {{变量}}");
                        }
                        if small_button(ui, "移除", Icon::Close) {
                            remove = Some(i);
                        }
                    });
                });
        });
    if let Some(i) = remove {
        if i < d.uploads.len() {
            d.uploads.remove(i);
        } else {
            d.form.remove(i - d.uploads.len());
        }
    }
}
