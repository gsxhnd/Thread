use crate::app::{Change, Source, Workspace};
use cpui::{IconName as Icon, Ui};
impl Workspace {
    pub(super) fn dialogs(&mut self, ui: &mut Ui<'_>) {
        if ui
            .alert_dialog(
                "exit",
                if self.runner.running() {
                    "停止集合测试、放弃更改并退出？"
                } else {
                    "放弃未保存的更改并退出？"
                },
            )
            .cancel("继续编辑")
            .confirm("退出")
            .danger()
            .confirmed()
        {
            ui.quit();
        }
        if ui
            .alert_dialog("discard", "关闭这个标签？")
            .description("未保存的内容会丢失，正在运行的任务也会停止。")
            .cancel("取消")
            .confirm("关闭")
            .danger()
            .confirmed()
        {
            self.close(self.closing);
        }
        if ui
            .alert_dialog("clear", "清空会话历史？")
            .cancel("取消")
            .confirm("清空")
            .danger()
            .confirmed()
        {
            self.clear_history();
        }
        if ui
            .alert_dialog("delete", "从集合中删除请求？")
            .cancel("取消")
            .confirm("删除")
            .danger()
            .confirmed()
        {
            self.store(ui, Change::Delete);
        }
        if ui
            .alert_dialog("env-delete", "删除当前环境和变量？")
            .cancel("取消")
            .confirm("删除")
            .danger()
            .confirmed()
            && self.environments.len() > 1
        {
            self.environments.remove(self.environment);
            self.environment = 0;
        }
        if ui.alert_dialog("env-save", "保存当前工作区的所有环境？")
            .description("变量值会明文写入 zerda.environments.json。请先移除敏感值，或使用请求的专用鉴权输入框。")
            .cancel("取消").confirm("保存").confirmed() {
            self.save_environments(ui);
        }
        if ui
            .alert_dialog("switch", "放弃环境更改并切换工作区？")
            .description("当前环境中尚未保存的更改会丢失。")
            .cancel("取消")
            .confirm("切换")
            .danger()
            .confirmed()
            && let Some(path) = self.pending_workspace.take()
        {
            self.load_workspace(ui, path);
        }
        if ui
            .alert_dialog(
                "folder-delete",
                format_args!(
                    "删除文件夹「{}」？",
                    super::sidebar::folder_label(&self.folders[self.removing])
                ),
            )
            .description(format_args!(
                "其中的 {} 个请求会移到默认集合，不会被删除。",
                self.saved
                    .iter()
                    .filter(|d| d.group == self.folders[self.removing])
                    .count()
            ))
            .cancel("取消")
            .confirm("删除")
            .danger()
            .confirmed()
        {
            self.store(ui, Change::Remove(self.removing));
        }
        if ui
            .alert_dialog("run", "发送已勾选的请求？")
            .description(format_args!(
                "将使用「{}」环境，按顺序发送 {} 个已保存的请求。写入和删除操作会实际生效。",
                self.environments[self.environment].name,
                self.runner.rows.iter().filter(|r| r.selected).count()
            ))
            .cancel("取消")
            .confirm("开始运行")
            .confirmed()
        {
            self.start_run(ui.waker());
        }
        ui.dialog("import").title("导入 cURL").children(|ui| {
            ui.text("粘贴浏览器或终端复制的 Bash 命令。仅创建草稿，不执行命令或读取本地文件。")
                .text_sm()
                .muted();
            if ui
                .textarea(&mut self.import_command)
                .h(158)
                .w_fill()
                .mono()
                .autofocus()
                .placeholder("curl 'https://api.example.com/users' ")
                .changed()
            {
                self.import_error.clear();
            }
            if !self.import_error.is_empty() {
                ui.alert(&self.import_error).danger();
            }
            ui.row().w_fill().gap(8).children(|ui| {
                ui.spacer();
                if ui.button("取消").ghost().clicked() {
                    ui.close_dialog("import");
                }
                if ui
                    .button("导入为新请求")
                    .primary()
                    .disabled(self.import_command.trim().is_empty())
                    .clicked()
                {
                    match self.import_curl() {
                        Ok(()) => {
                            ui.close_dialog("import");
                            ui.toast("已导入，请检查地址、认证和请求头").success();
                        }
                        Err(e) => self.import_error = e,
                    }
                }
            });
        });
        if !ui.is_dialog_open("import") {
            self.import_command.clear();
            self.import_error.clear();
        }
        let renaming = self.folder_index.is_some();
        let mut named = false;
        ui.dialog("folder")
            .title(if renaming {
                "重命名文件夹"
            } else {
                "新建文件夹"
            })
            .children(|ui| {
                let input = ui
                    .text_input(&mut self.folder_name)
                    .placeholder("文件夹名称")
                    .w_fill()
                    .autofocus()
                    .response();
                named = input.submitted();
                if input.changed() {
                    self.folder_error.clear();
                }
                if !self.folder_error.is_empty() {
                    ui.alert(&self.folder_error).danger();
                }
                ui.row().w_fill().gap(8).children(|ui| {
                    ui.spacer();
                    if ui.button("取消").ghost().clicked() {
                        ui.close_dialog("folder");
                    }
                    if ui
                        .button(if renaming { "保存" } else { "创建" })
                        .primary()
                        .disabled(self.folder_name.trim().is_empty())
                        .clicked()
                    {
                        named = true;
                    }
                });
            });
        if named {
            let name = self.folder_name.trim().to_owned();
            if name == super::sidebar::DEFAULT_FOLDER {
                self.folder_error = "「默认集合」是内置文件夹的名称".into();
            } else if self
                .folders
                .iter()
                .enumerate()
                .any(|(i, f)| *f == name && Some(i) != self.folder_index)
            {
                self.folder_error = "已存在同名文件夹".into();
            } else {
                self.store(
                    ui,
                    match self.folder_index {
                        Some(index) => Change::Rename { index, name },
                        None => Change::Create(name),
                    },
                );
                ui.close_dialog("folder");
            }
        }
        if !ui.is_dialog_open("folder") {
            self.folder_index = None;
            self.folder_name.clear();
            self.folder_error.clear();
        }
        ui.dialog("save").title("保存请求").children(|ui| {
            let current = match self.tab().source {
                Source::Saved(i) => Some(i),
                _ => None,
            };
            ui.text_input(&mut self.save_name)
                .placeholder("请求名称（默认使用 URL）")
                .w_fill()
                .autofocus();
            ui.text_input(&mut self.save_group)
                .icon(Icon::Folder)
                .placeholder("集合名称（留空使用默认集合）")
                .w_fill();
            ui.text("请求以明文存储。专用鉴权框内的令牌和密码不会写入请求文件。")
                .muted()
                .text_sm();
            ui.row().w_fill().gap(8).children(|ui| {
                ui.spacer();
                if ui.button("取消").ghost().clicked() {
                    ui.close_dialog("save");
                }
                if current.is_some() && ui.button("另存为").clicked() {
                    self.store(ui, Change::Save(self.saved.len()));
                    ui.close_dialog("save");
                }
                if ui.button("保存").primary().clicked() {
                    self.store(ui, Change::Save(current.unwrap_or(self.saved.len())));
                    ui.close_dialog("save");
                }
            });
        });
    }
}
