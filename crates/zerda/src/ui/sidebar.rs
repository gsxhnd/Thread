use super::{small_button, theme};
use crate::app::{Row, Slot, Source, View, Workspace};
use cpui::{FileDialog, IconName as Icon, Response, Ui};
use zerda_model::{Draft, Environment};
use zerda_settings::Settings;

/// The name the default folder is shown under.
pub(super) const DEFAULT_FOLDER: &str = "默认集合";

pub(super) fn folder_label(name: &str) -> &str {
    if name.is_empty() {
        DEFAULT_FOLDER
    } else {
        name
    }
}

/// The width of the side panel: what the settings ask for, kept within a share of the window.
pub fn width(window: f32, settings: &Settings) -> f32 {
    (settings.sidebar_width as f32).min(window * 0.3).round()
}

/// What the pointer carries along the request list.
#[derive(Clone, Copy)]
enum Drag {
    Request(usize),
    Folder(usize),
    /// An example request, which joins the collection where it is let go.
    Example(usize),
}

/// What the list is asked for while it is drawn, carried out once every row is in place.
#[derive(Default)]
struct Intent {
    open: Option<Source>,
    toggle: Option<Row>,
    place: Option<(usize, Slot)>,
    copy: Option<(usize, Slot)>,
    shift: Option<(usize, usize, bool)>,
    step: Option<(usize, bool)>,
    rename: Option<usize>,
    remove: Option<usize>,
    delete: Option<usize>,
    new_folder: bool,
}

/// The side panel of the view at hand: the request list, the history, the environments of the
/// workspace or the settings of the capture proxy.
pub fn show(ui: &mut Ui<'_>, app: &mut Workspace) {
    match app.view {
        View::Environments => environments(ui, app),
        View::Capture => proxy(ui, app),
        _ => requests(ui, app),
    }
}

/// The workspace the open requests belong to, with the menu that opens another one.
pub(super) fn workspace(ui: &mut Ui<'_>, app: &mut Workspace) {
    let t = ui.theme();
    let label = app
        .storage
        .as_ref()
        .ok()
        .filter(|p| p.ends_with("zerda.requests.json"))
        .and_then(|p| p.parent()?.file_name()?.to_str())
        .unwrap_or("默认工作区");
    let (_, menu) = ui
        .row()
        .w_fill()
        .h(34)
        .px(6)
        .gap(8)
        .items_center()
        .rounded(t.radius)
        .hover(|s| s.bg(t.muted))
        .children_with_response(|ui| {
            ui.text(label)
                .font_semibold()
                .text_size(t.font_size + 1.)
                .w_fill()
                .truncate();
            ui.icon(Icon::ChevronDown)
                .size(15)
                .text_color(t.muted_foreground);
        });
    if let Ok(path) = &app.storage {
        ui.tooltip(&menu, path.display());
    }
    ui.dropdown_menu(&menu).children(|ui| {
        if ui.menu_item("选择工作区目录…").clicked() {
            ui.show_file_dialog(
                "workspace",
                FileDialog::open_folder().title("打开或创建工作区"),
            );
        }
        if ui.menu_item("返回默认工作区").clicked() {
            app.switch_workspace(ui, zerda_store::path());
        }
    });
    if let Some(dir) = ui
        .file_dialog_result("workspace")
        .and_then(|paths| paths.first())
        .cloned()
    {
        app.switch_workspace(ui, Ok(dir.join("zerda.requests.json")));
    }
}

fn requests(ui: &mut Ui<'_>, app: &mut Workspace) {
    let history = app.view == View::History;
    let compact = ui.window_size().0 < 940. || ui.theme().font_size > 15.;
    let mut intent = Intent::default();
    ui.column()
        .fill()
        .px(10)
        .pt(8)
        .pb(10)
        .gap(10)
        .children(|ui| {
            if ui
                .text_input(&mut app.search)
                .icon(Icon::Search)
                .clearable()
                .placeholder(if compact {
                    "搜索请求"
                } else {
                    "搜索请求或 URL"
                })
                .w_fill()
                .changed()
            {
                app.filter_saved();
            }
            ui.row()
                .w_fill()
                .px(6)
                .gap(6)
                .items_center()
                .children(|ui| {
                    let title = if history {
                        "历史记录"
                    } else if compact {
                        "请求"
                    } else {
                        "请求列表"
                    };
                    ui.text(title).font_semibold().muted().text_sm().truncate();
                    if history {
                        ui.text(app.history.len()).muted().text_sm();
                    } else if app.runner.running() && !compact {
                        ui.spinner().size(14);
                    } else {
                        ui.text(app.saved.len() + app.examples.len())
                            .muted()
                            .text_sm();
                    }
                    ui.spacer();
                    if history {
                        if small_button(ui, "清空历史", Icon::Trash) {
                            ui.open_dialog("clear");
                        }
                    } else {
                        if small_button(ui, "集合测试", Icon::Play) {
                            app.show_runner();
                        }
                        if small_button(ui, "新建文件夹", Icon::FolderPlus) {
                            intent.new_folder = true;
                        }
                        super::new_menu(ui, app);
                    }
                });
            let height = ui.theme().control_height + 4.;
            if history {
                let query = app.search.trim().to_lowercase();
                let rows: Vec<_> = app
                    .history
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.draft.matches(&query))
                    .collect();
                if rows.is_empty() {
                    ui.text("暂无匹配的历史记录").muted();
                }
                ui.list(rows.len()).row_height(38).fill().show(|ui, i| {
                    let (index, e) = rows[i];
                    let source = Source::History(index);
                    let status = e
                        .result
                        .as_ref()
                        .map_or_else(|_| "失败".into(), |r| r.status.as_u16().to_string());
                    if entry(ui, &e.draft, source == app.tab().source, Some(&status)).clicked() {
                        intent.open = Some(source);
                    }
                });
                return;
            }
            if app.rows.is_empty() {
                ui.text("没有匹配的请求").muted();
            }
            let view: &Workspace = app;
            ui.list(view.rows.len())
                .row_height(height)
                .fill()
                .show(|ui, i| match view.rows[i] {
                    Row::Folder(index) => folder(ui, view, index, &mut intent),
                    Row::Empty(index) => empty(ui, index, &mut intent),
                    Row::Saved(index) => saved(ui, view, index, &mut intent),
                    Row::Examples => {
                        let t = ui.theme();
                        let collapsed =
                            !view.settings.show_examples && view.search.trim().is_empty();
                        let (_, r) = ui
                            .row()
                            .fill()
                            .gap(6)
                            .rounded(t.radius_sm)
                            .items_center()
                            .px(6)
                            .hover(|s| s.bg(t.muted))
                            .children_with_response(|ui| {
                                ui.icon(if collapsed {
                                    Icon::ChevronRight
                                } else {
                                    Icon::ChevronDown
                                })
                                .size(13)
                                .text_color(t.muted_foreground);
                                ui.icon(Icon::Flask).size(16).text_color(t.muted_foreground);
                                ui.text("示例请求").font_medium().w_fill().truncate();
                            });
                        if r.clicked() {
                            intent.toggle = Some(Row::Examples);
                        }
                    }
                    Row::Example(index) => {
                        let source = Source::Example(index);
                        let r = entry(
                            ui,
                            &view.examples[index],
                            view.view == View::Collection && view.tab().source == source,
                            None,
                        );
                        if r.clicked() {
                            intent.open = Some(source);
                        }
                        ui.drag_source(&r, || Drag::Example(index));
                    }
                });
            if let Some(&drag) = ui.drag_payload::<Drag>() {
                ui.drag_preview(|ui| {
                    ui.row().gap(8).items_center().children(|ui| match drag {
                        Drag::Request(index) => {
                            let draft = &view.saved[index];
                            theme::method(ui, draft.label());
                            ui.text(draft.title()).w(200).truncate();
                        }
                        Drag::Folder(index) => {
                            ui.icon(Icon::Folder).size(15);
                            ui.text(view.folders[index].as_str()).w(200).truncate();
                        }
                        Drag::Example(index) => {
                            let draft = &view.examples[index];
                            theme::method(ui, draft.label());
                            ui.text(draft.title()).w(200).truncate();
                        }
                    });
                });
            }
        });
    if let Some(row) = intent.toggle {
        if let Row::Folder(index) = row {
            let key = &app.folders[index];
            if !app.collapsed.remove(key) {
                app.collapsed.insert(key.clone());
            }
        } else {
            app.settings.show_examples = !app.settings.show_examples;
        }
        app.filter_saved();
    }
    if let Some(source) = intent.open {
        if !history {
            app.view = View::Collection;
        }
        app.open(source);
    }
    if let Some((from, slot)) = intent.place
        && let Some(change) = app.place(from, slot)
    {
        app.store(ui, change);
    }
    if let Some((example, slot)) = intent.copy
        && let Some(change) = app.copy(example, slot)
    {
        app.store(ui, change);
    }
    if let Some((from, to, after)) = intent.shift
        && let Some(change) = app.shift(from, to, after)
    {
        app.store(ui, change);
    }
    if let Some((index, down)) = intent.step
        && let Some(change) = app.step(index, down)
    {
        app.store(ui, change);
    }
    if intent.new_folder {
        app.folder_index = None;
        ui.open_dialog("folder");
    }
    if let Some(index) = intent.rename {
        app.folder_index = Some(index);
        app.folder_name.clone_from(&app.folders[index]);
        ui.open_dialog("folder");
    }
    if let Some(index) = intent.remove {
        app.removing = index;
        ui.open_dialog("folder-delete");
    }
    if let Some(index) = intent.delete {
        app.view = View::Collection;
        app.open(Source::Saved(index));
        ui.open_dialog("delete");
    }
}

/// A line over the row a drag is over, marking where what is carried would go.
fn marker(ui: &mut Ui<'_>, after: bool) {
    let t = ui.theme();
    ui.row()
        .w_fill()
        .h(2)
        .rounded_full()
        .bg(t.accent)
        .when(after, |s| s.self_end())
        .children(|_| {});
}

/// The header of a folder: it folds the folder away, takes requests dropped on it, and is
/// itself dragged to its place among the other folders.
fn folder(ui: &mut Ui<'_>, app: &Workspace, index: usize, intent: &mut Intent) {
    let t = ui.theme();
    let name = app.folders[index].as_str();
    let default = index == 0;
    let collapsed = app.collapsed.contains(name) && app.search.trim().is_empty();
    let count = app.saved.iter().filter(|d| d.group == name).count();
    let mut menu = None;
    ui.stack().fill().children(|ui| {
        let (_, r) = ui
            .row()
            .fill()
            .gap(6)
            .rounded(t.radius_sm)
            .items_center()
            .px(6)
            .hover(|s| s.bg(t.muted))
            .children_with_response(|ui| {
                ui.icon(if collapsed {
                    Icon::ChevronRight
                } else {
                    Icon::ChevronDown
                })
                .size(13)
                .text_color(t.muted_foreground);
                ui.icon(if collapsed {
                    Icon::Folder
                } else {
                    Icon::FolderOpen
                })
                .size(16)
                .text_color(t.muted_foreground);
                ui.text(folder_label(name))
                    .font_medium()
                    .w_fill()
                    .truncate();
                if count > 0 {
                    ui.text(count).text_sm().muted();
                }
                if !default {
                    menu = Some(
                        ui.button("文件夹操作")
                            .icon(Icon::More)
                            .icon_only()
                            .small()
                            .ghost()
                            .tooltip("文件夹操作")
                            .response(),
                    );
                }
            });
        if r.clicked() {
            intent.toggle = Some(Row::Folder(index));
        }
        if !default {
            ui.drag_source(&r, || Drag::Folder(index));
        }
        let (into, beside, dropped) = {
            let mut target = ui.drop_target::<Drag>(&r);
            let after = target.pointer_relative().is_some_and(|(_, y)| y >= 0.5);
            let payload = target.payload().copied();
            let into = matches!(payload, Some(Drag::Request(_) | Drag::Example(_)));
            let beside = matches!(payload, Some(Drag::Folder(from))
                if from != index && (!default || after));
            (into, beside.then_some(after), target.drop())
        };
        if ui.is_dragging() {
            if into {
                ui.row()
                    .fill()
                    .rounded(t.radius_sm)
                    .border(1, t.accent)
                    .children(|_| {});
            } else if let Some(after) = beside {
                marker(ui, after);
            }
        }
        match dropped {
            Some(Drag::Request(from)) if into => intent.place = Some((from, Slot::Into(index))),
            Some(Drag::Example(example)) if into => {
                intent.copy = Some((example, Slot::Into(index)));
            }
            Some(Drag::Folder(from)) if beside.is_some() => {
                intent.shift = Some((from, index, beside.unwrap_or(false)));
            }
            _ => {}
        }
        if let Some(menu) = menu {
            ui.dropdown_menu(&menu)
                .children(|ui| folder_menu(ui, app.folders.len(), index, intent));
        }
        if !default {
            ui.context_menu(&r)
                .children(|ui| folder_menu(ui, app.folders.len(), index, intent));
        }
    });
}

fn folder_menu(ui: &mut Ui<'_>, folders: usize, index: usize, intent: &mut Intent) {
    if ui.menu_item("重命名").icon(Icon::Edit).clicked() {
        intent.rename = Some(index);
    }
    if ui
        .menu_item("上移")
        .icon(Icon::ArrowUp)
        .disabled(index <= 1)
        .clicked()
    {
        intent.shift = Some((index, index - 1, false));
    }
    if ui
        .menu_item("下移")
        .icon(Icon::ArrowDown)
        .disabled(index + 1 >= folders)
        .clicked()
    {
        intent.shift = Some((index, index + 1, true));
    }
    ui.menu_separator();
    if ui
        .menu_item("删除文件夹")
        .icon(Icon::Trash)
        .danger()
        .clicked()
    {
        intent.remove = Some(index);
    }
}

/// The place a request takes in an open folder that holds none.
fn empty(ui: &mut Ui<'_>, index: usize, intent: &mut Intent) {
    let t = ui.theme();
    let (_, r) = ui
        .row()
        .fill()
        .pl(24)
        .pr(8)
        .items_center()
        .rounded(t.radius_sm)
        .children_with_response(|ui| {
            ui.text("拖拽请求到这里").text_sm().muted().truncate();
        });
    let mut target = ui.drop_target::<Drag>(&r);
    let over = target.hovered();
    match target.drop() {
        Some(Drag::Request(from)) if over => intent.place = Some((from, Slot::Into(index))),
        Some(Drag::Example(example)) if over => {
            intent.copy = Some((example, Slot::Into(index)));
        }
        _ => {}
    }
}

/// A saved request: a click opens it, a drag moves it within its folder or into another one.
fn saved(ui: &mut Ui<'_>, app: &Workspace, index: usize, intent: &mut Intent) {
    let source = Source::Saved(index);
    ui.stack().fill().children(|ui| {
        let r = entry(
            ui,
            &app.saved[index],
            app.view == View::Collection && app.tab().source == source,
            None,
        );
        if r.clicked() {
            intent.open = Some(source);
        }
        ui.drag_source(&r, || Drag::Request(index));
        let (slot, dropped) = {
            let mut target = ui.drop_target::<Drag>(&r);
            let over = match target.payload() {
                Some(Drag::Request(from)) => *from != index,
                Some(Drag::Example(_)) => true,
                _ => false,
            };
            let slot = over.then(|| {
                let after = target.pointer_relative().is_some_and(|(_, y)| y >= 0.5);
                if after {
                    Slot::After(index)
                } else {
                    Slot::Before(index)
                }
            });
            (slot, target.drop())
        };
        if ui.is_dragging()
            && let Some(slot) = slot
        {
            marker(ui, matches!(slot, Slot::After(_)));
        }
        match (dropped, slot) {
            (Some(Drag::Request(from)), Some(slot)) => intent.place = Some((from, slot)),
            (Some(Drag::Example(example)), Some(slot)) => intent.copy = Some((example, slot)),
            _ => {}
        }
        ui.context_menu(&r).children(|ui| {
            if ui.menu_item("上移").icon(Icon::ArrowUp).clicked() {
                intent.step = Some((index, false));
            }
            if ui.menu_item("下移").icon(Icon::ArrowDown).clicked() {
                intent.step = Some((index, true));
            }
            ui.submenu("移到文件夹").children(|ui| {
                for (folder, name) in app.folders.iter().enumerate() {
                    if ui.menu_item(folder_label(name)).clicked() {
                        intent.place = Some((index, Slot::Into(folder)));
                    }
                }
            });
            ui.menu_separator();
            if ui
                .menu_item("从集合中删除")
                .icon(Icon::Trash)
                .danger()
                .clicked()
            {
                intent.delete = Some(index);
            }
        });
    });
}

fn entry(ui: &mut Ui<'_>, draft: &Draft, active: bool, status: Option<&str>) -> Response {
    let t = ui.theme();
    let (_, r) = ui
        .row()
        .fill()
        .pl(24)
        .pr(8)
        .gap(8)
        .items_center()
        .rounded(t.radius_sm)
        .when(active, |s| s.bg(theme::tint(t)))
        .hover(|s| s.bg(if active { theme::tint(t) } else { t.muted }))
        .children_with_response(|ui| {
            ui.row()
                .w(49)
                .items_center()
                .children(|ui| theme::method(ui, draft.label()));
            ui.text(draft.title())
                .w_fill()
                .truncate()
                .text_color(if active {
                    theme::accent_ink(t)
                } else {
                    t.foreground
                });
            if let Some(s) = status {
                ui.text(s).text_sm().mono().muted();
            }
        });
    ui.tooltip(&r, &draft.url);
    r
}

/// The environments of the workspace, one of which the editor shows.
fn environments(ui: &mut Ui<'_>, app: &mut Workspace) {
    let t = ui.theme();
    let mut pick = None;
    ui.column()
        .fill()
        .px(10)
        .pt(8)
        .pb(10)
        .gap(10)
        .children(|ui| {
            ui.row()
                .w_fill()
                .px(6)
                .gap(6)
                .items_center()
                .children(|ui| {
                    ui.text("环境变量").font_semibold().muted().text_sm();
                    ui.spacer();
                    if small_button(ui, "新建环境", Icon::Plus) {
                        app.environment = app.environments.len();
                        app.environments
                            .push(Environment::new(format!("环境 {}", app.environment + 1)));
                    }
                });
            let height = t.control_height + 4.;
            ui.list(app.environments.len())
                .row_height(height)
                .fill()
                .show(|ui, i| {
                    let env = &app.environments[i];
                    let active = app.environment == i;
                    let color = if active {
                        theme::accent_ink(t)
                    } else {
                        t.foreground
                    };
                    let (_, r) = ui
                        .row()
                        .fill()
                        .px(8)
                        .gap(8)
                        .items_center()
                        .rounded(t.radius_sm)
                        .when(active, |s| s.bg(theme::tint(t)))
                        .hover(|s| s.bg(if active { theme::tint(t) } else { t.muted }))
                        .children_with_response(|ui| {
                            ui.icon(Icon::Layers).size(15).text_color(if active {
                                theme::accent_ink(t)
                            } else {
                                t.muted_foreground
                            });
                            ui.text(if env.name.is_empty() {
                                "未命名"
                            } else {
                                env.name.as_str()
                            })
                            .w_fill()
                            .truncate()
                            .text_color(color);
                            let count = env.vars.iter().filter(|f| f.active()).count();
                            if count > 0 {
                                ui.text(count).text_sm().muted();
                            }
                        });
                    if r.clicked() {
                        pick = Some(i);
                    }
                });
            ui.text("使用 {{变量名}} 引用变量。")
                .text_sm()
                .muted()
                .w_fill();
        });
    if let Some(index) = pick {
        app.environment = index;
    }
}

/// Where the capture proxy listens, beside the requests it has recorded.
fn proxy(ui: &mut Ui<'_>, app: &mut Workspace) {
    let t = ui.theme();
    let mut port_changed = false;
    let cap = &mut app.capture;
    let running = cap.active();
    ui.column()
        .fill()
        .px(10)
        .pt(8)
        .pb(10)
        .gap(10)
        .children(|ui| {
            ui.row()
                .w_fill()
                .px(6)
                .gap(6)
                .items_center()
                .children(|ui| {
                    ui.text("本机代理").font_semibold().muted().text_sm();
                    ui.spacer();
                    if running {
                        ui.badge("监听中").success();
                    }
                });
            ui.column()
                .w_fill()
                .rounded(t.radius)
                .p(12)
                .gap(8)
                .bg(theme::quiet(t))
                .children(|ui| {
                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        ui.text("127.0.0.1").mono().font_medium();
                        ui.spacer();
                        if super::icon_button(ui, "复制代理地址", Icon::Copy) {
                            ui.copy_text(format!("http://127.0.0.1:{}", cap.proxy.port));
                            ui.toast("代理地址已复制").success();
                        }
                    });
                    port_changed = ui
                        .number_input(&mut cap.proxy.port, 1024..=65535)
                        .w_fill()
                        .disabled(running)
                        .changed();
                });
            ui.text("启动后，将测试客户端的 HTTP 代理设为上方地址。")
                .muted()
                .text_sm()
                .w_fill();
            ui.text("只记录 HTTP 请求的基本信息，不修改系统代理或解密 HTTPS。")
                .muted()
                .text_sm()
                .w_fill();
        });
    if port_changed {
        app.settings.proxy_port = app.capture.proxy.port;
    }
}
