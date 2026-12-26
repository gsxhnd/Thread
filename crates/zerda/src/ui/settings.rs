//! The settings window: every preference of the application in one place. A change applies to all
//! windows at once and is stored by the frame that follows.
use super::{SEND_KEYS, art, chrome, theme, window_shell};
use crate::app::Workspace;
use cpui::{Align, Color, FileDialog, IconName as Icon, Theme, Ui};
use zerda_settings::{
    Accent, Appearance, Density, FONT_SIZE, HISTORY, MonoFont, PORT, RADIUS, RAIL,
    ResponsePosition, SIDEBAR, Settings, TIMEOUT, UiFont,
};
use zerda_store as store;

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Appearance,
    Requests,
    Workspace,
    Capture,
    About,
}

const SECTIONS: [(Section, Icon, &str); 5] = [
    (Section::Appearance, Icon::Palette, "外观"),
    (Section::Requests, Icon::Send, "请求"),
    (Section::Workspace, Icon::Folders, "工作区"),
    (Section::Capture, Icon::Wifi, "抓包"),
    (Section::About, Icon::Info, "关于"),
];

/// The title and the one-line description above each section's cards.
const SECTION_INTRO: [(Section, &str, &str); 5] = [
    (
        Section::Appearance,
        "外观",
        "主题、字体与界面尺寸，改动立即应用到所有窗口",
    ),
    (
        Section::Requests,
        "请求",
        "新请求的默认值、会话历史与响应面板",
    ),
    (Section::Workspace, "工作区", "集合目录与示例请求"),
    (Section::Capture, "抓包", "本机 HTTP 代理的设置与运行状态"),
    (Section::About, "关于", "版本、快捷键与本地数据文件"),
];

/// The families offered for the text of the interface.
const UI_FONTS: [(UiFont, &str); 6] = [
    (UiFont::System, "系统默认"),
    (UiFont::PingFang, "苹方"),
    (UiFont::YaHei, "微软雅黑"),
    (UiFont::NotoSans, "思源黑体"),
    (UiFont::HelveticaNeue, "Helvetica Neue"),
    (UiFont::SegoeUi, "Segoe UI"),
];

/// The families offered for the text that lines up.
const MONO_FONTS: [(MonoFont, &str); 8] = [
    (MonoFont::System, "系统默认"),
    (MonoFont::SfMono, "SF Mono"),
    (MonoFont::Menlo, "Menlo"),
    (MonoFont::JetBrainsMono, "JetBrains Mono"),
    (MonoFont::CascadiaCode, "Cascadia Code"),
    (MonoFont::Consolas, "Consolas"),
    (MonoFont::FiraCode, "Fira Code"),
    (MonoFont::DejaVuSansMono, "DejaVu Sans Mono"),
];

pub fn show(ui: &mut Ui<'_>, app: &mut Workspace) {
    let corners = app.settings.window_corners;
    window_shell(ui, corners, |ui| {
        let t = ui.theme();
        ui.row()
            .w_fill()
            .h(chrome::HEIGHT)
            .px(14)
            .gap(8)
            .items_center()
            .drag_window()
            .children(|ui| {
                #[cfg(target_os = "macos")]
                chrome::buttons(ui);
                ui.icon(Icon::Settings)
                    .size(16)
                    .text_color(t.muted_foreground);
                ui.text("设置").font_semibold();
                ui.spacer();
                #[cfg(not(target_os = "macos"))]
                chrome::buttons(ui);
            });
        ui.row().w_fill().h(1.).bg(t.border).children(|_| {});
        let section = ui.local("section", || Section::Appearance);
        let mut pick = None;
        ui.row().fill().children(|ui| {
            ui.column()
                .w(196.)
                .h_fill()
                .bg(theme::quiet(t))
                .px(10.)
                .py(14.)
                .gap(14.)
                .children(|ui| {
                    ui.row().px(10.).children(|ui| {
                        ui.text("分类").text_sm().font_semibold().muted();
                    });
                    ui.column().gap(2.).children(|ui| {
                        for (id, icon, name) in SECTIONS {
                            let selected = section == id;
                            let color = if selected {
                                theme::accent_ink(t)
                            } else {
                                t.muted_foreground
                            };
                            let (_, r) = ui
                                .row()
                                .w_fill()
                                .h(t.control_height + 4.)
                                .px(10)
                                .gap(10)
                                .items_center()
                                .rounded(t.radius)
                                .when(selected, |s| s.bg(theme::tint(t)))
                                .hover(|s| {
                                    s.bg(if selected {
                                        theme::tint(t)
                                    } else {
                                        t.surface.mix(t.foreground, 0.04)
                                    })
                                })
                                .children_with_response(|ui| {
                                    ui.icon(icon).size(16).text_color(color);
                                    ui.text(name).font_medium().text_color(color);
                                });
                            if r.clicked() {
                                pick = Some(id);
                            }
                        }
                    });
                    ui.spacer();
                    ui.row().px(10.).children(|ui| {
                        ui.text(format_args!("Zerda {}", env!("CARGO_PKG_VERSION")))
                            .text_sm()
                            .muted();
                    });
                });
            ui.column().w(1.).h_fill().bg(t.border).children(|_| {});
            ui.scroll().fill().children(|ui| {
                ui.column()
                    .w_fill()
                    .px(20.)
                    .pt(18.)
                    .pb(20.)
                    .gap(14.)
                    .children(|ui| {
                        let (title, intro) = SECTION_INTRO
                            .iter()
                            .find(|(id, _, _)| *id == section)
                            .map(|(_, title, intro)| (*title, *intro))
                            .unwrap_or(("", ""));
                        ui.column().gap(3.).children(|ui| {
                            ui.text(title)
                                .text_size(t.font_size_heading)
                                .font_semibold();
                            ui.text(intro).text_sm().muted();
                        });
                        match section {
                            Section::Appearance => appearance(ui, app),
                            Section::Requests => requests(ui, app),
                            Section::Workspace => workspace(ui, app),
                            Section::Capture => capture(ui, app),
                            Section::About => about(ui, app),
                        }
                    });
            });
        });
        if let Some(section) = pick {
            ui.local_mut(
                "section",
                || Section::Appearance,
                |current| {
                    *current = section;
                },
            );
        }
    });
}

/// A titled group of settings on a surface of its own.
fn card(ui: &mut Ui<'_>, title: &str, body: impl FnOnce(&mut Ui<'_>)) {
    let t = ui.theme();
    ui.column()
        .w_fill()
        .rounded(t.radius_lg)
        .bg(t.surface)
        .border(1, t.border)
        .children(|ui| {
            ui.row().w_fill().px(14.).pt(12.).pb(8.).children(|ui| {
                ui.text(title).text_sm().font_semibold().muted();
            });
            body(ui);
        });
}

/// One setting: its name and a hint on the left, its control on the right, under a hairline.
fn item(ui: &mut Ui<'_>, label: &str, hint: &str, control: impl FnOnce(&mut Ui<'_>)) {
    let t = ui.theme();
    ui.row().w_fill().h(1.).bg(t.border).children(|_| {});
    ui.row()
        .w_fill()
        .px(14.)
        .py(11.)
        .gap(16.)
        .items_center()
        .children(|ui| {
            ui.column().w_fill().gap(2.).children(|ui| {
                ui.text(label).font_medium();
                if !hint.is_empty() {
                    ui.text(hint).text_sm().muted();
                }
            });
            control(ui);
        });
}

/// One setting whose control needs the full width of the card, below its name and hint.
fn item_stacked(ui: &mut Ui<'_>, label: &str, hint: &str, control: impl FnOnce(&mut Ui<'_>)) {
    let t = ui.theme();
    ui.row().w_fill().h(1.).bg(t.border).children(|_| {});
    ui.column()
        .w_fill()
        .px(14.)
        .pt(11.)
        .pb(13.)
        .gap(10.)
        .children(|ui| {
            ui.column().gap(2.).children(|ui| {
                ui.text(label).font_medium();
                if !hint.is_empty() {
                    ui.text(hint).text_sm().muted();
                }
            });
            control(ui);
        });
}

fn slider_row(
    ui: &mut Ui<'_>,
    label: &str,
    hint: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    step: u32,
    unit: &str,
) {
    item(ui, label, hint, |ui| {
        ui.row().gap(10.).items_center().children(|ui| {
            ui.slider(value, range).step(step).w(190.);
            ui.text(format_args!("{value} {unit}"))
                .mono()
                .text_sm()
                .muted()
                .w(52.);
        });
    });
}

/// A round dot of a color, ringed while it is the one at hand.
fn swatch(ui: &mut Ui<'_>, color: Color, selected: bool, tip: &str) -> bool {
    let t = ui.theme();
    let (_, r) = ui
        .row()
        .size(24., 24.)
        .center()
        .rounded_full()
        .border(
            if selected { 2. } else { 1. },
            if selected { t.foreground } else { t.border },
        )
        .children_with_response(|ui| {
            ui.row()
                .size(14., 14.)
                .rounded_full()
                .bg(color)
                .children(|_| {});
        });
    ui.tooltip(&r, tip);
    r.clicked()
}

/// A miniature window painted in the colors of a complete theme, with its name underneath.
fn theme_card(ui: &mut Ui<'_>, name: &str, colors: Theme, selected: bool) -> bool {
    let t = ui.theme();
    let mut clicked = false;
    ui.column().w_fill().gap(6.).children(|ui| {
        let (_, r) = ui
            .row()
            .w_fill()
            .h(50.)
            .px(7.)
            .py(5.)
            .rounded(t.radius)
            .bg(colors.background)
            .border(
                if selected { 2. } else { 1. },
                if selected { t.foreground } else { t.border },
            )
            .hover(|s| {
                s.border(
                    if selected { 2. } else { 1. },
                    if selected {
                        t.foreground
                    } else {
                        t.border_strong
                    },
                )
            })
            .children_with_response(|ui| {
                ui.column()
                    .w_fill()
                    .h_fill()
                    .rounded(4.)
                    .bg(colors.surface)
                    .border(1, colors.border)
                    .children(|ui| {
                        ui.row()
                            .w_fill()
                            .h(12.)
                            .px(6.)
                            .gap(4.)
                            .items_center()
                            .bg(colors.muted)
                            .children(|ui| {
                                ui.row()
                                    .size(5., 5.)
                                    .rounded_full()
                                    .bg(colors.accent)
                                    .children(|_| {});
                                ui.row()
                                    .w(30.)
                                    .h(3.)
                                    .rounded_full()
                                    .bg(colors.border_strong)
                                    .children(|_| {});
                            });
                        ui.row()
                            .w_fill()
                            .px(6.)
                            .py(4.)
                            .gap(6.)
                            .items_center()
                            .children(|ui| {
                                ui.row()
                                    .w(36.)
                                    .h(10.)
                                    .rounded(3.)
                                    .bg(colors.accent)
                                    .children(|_| {});
                                ui.row()
                                    .w(44.)
                                    .h(3.)
                                    .rounded_full()
                                    .bg(colors.border)
                                    .children(|_| {});
                            });
                    });
            });
        ui.text(name)
            .w_fill()
            .text_sm()
            .font_medium()
            .text_align(Align::Center)
            .text_color(if selected {
                theme::accent_ink(t)
            } else {
                t.muted_foreground
            });
        if r.clicked() {
            clicked = true;
        }
    });
    clicked
}

/// A small tile painted in the colors of a palette, with its name below.
fn palette_tile(ui: &mut Ui<'_>, colors: Theme, name: &str, selected: bool) -> bool {
    let t = ui.theme();
    let mut clicked = false;
    ui.column().w(58.).gap(4.).children(|ui| {
        let (_, r) = ui
            .row()
            .w_fill()
            .h(30.)
            .px(5.)
            .gap(4.)
            .items_center()
            .rounded(t.radius_sm)
            .bg(colors.background)
            .border(
                if selected { 2. } else { 1. },
                if selected { t.foreground } else { t.border },
            )
            .children_with_response(|ui| {
                ui.row()
                    .w(18.)
                    .h(18.)
                    .rounded(3.)
                    .bg(colors.surface)
                    .border(1, colors.border)
                    .children(|_| {});
                ui.row()
                    .size(9., 9.)
                    .rounded_full()
                    .bg(colors.accent)
                    .children(|_| {});
            });
        ui.text(name)
            .w_fill()
            .text_sm()
            .text_align(Align::Center)
            .text_color(if selected {
                theme::accent_ink(t)
            } else {
                t.muted_foreground
            });
        if r.clicked() {
            clicked = true;
        }
    });
    clicked
}

fn appearance(ui: &mut Ui<'_>, app: &mut Workspace) {
    let dark = ui.theme().is_dark();
    card(ui, "主题", |ui| {
        item(
            ui,
            "外观模式",
            "跟随系统，或固定为浅色或深色",
            |ui| {
                ui.segmented(&mut app.settings.appearance)
                    .children(|group| {
                        group.item(Appearance::System, "跟随系统");
                        group.item(Appearance::Light, "浅色");
                        group.item(Appearance::Dark, "深色");
                    });
            },
        );
        let current = theme::preset(&app.settings);
        item_stacked(
            ui,
            "主题方案",
            "一键切换整套配色，也可在下方单独微调",
            |ui| {
                for (row, presets) in theme::THEMES.chunks(4).enumerate() {
                    ui.row().w_fill().gap(10.).children(|ui| {
                        for (col, preset) in presets.iter().enumerate() {
                            let colors = Settings {
                                palette: preset.palette,
                                accent: preset.accent,
                                ..app.settings.clone()
                            };
                            let colors = if dark {
                                theme::dark(&colors)
                            } else {
                                theme::light(&colors)
                            };
                            if theme_card(ui, preset.name, colors, current == Some(row * 4 + col)) {
                                app.settings.palette = preset.palette;
                                app.settings.accent = preset.accent;
                            }
                        }
                    });
                }
            },
        );
        item_stacked(
            ui,
            "配色底色",
            "界面背景、面板与边框的色系",
            |ui| {
                ui.flow().w_fill().gap(8.).gap_y(8.).children(|ui| {
                    for (palette, name) in theme::PALETTES {
                        let colors = Settings {
                            palette,
                            accent: Accent::Palette,
                            ..app.settings.clone()
                        };
                        let colors = if dark {
                            theme::dark(&colors)
                        } else {
                            theme::light(&colors)
                        };
                        if palette_tile(ui, colors, name, app.settings.palette == palette) {
                            app.settings.palette = palette;
                        }
                    }
                });
            },
        );
        let accent_name = theme::ACCENTS
            .iter()
            .find(|(accent, _)| *accent == app.settings.accent)
            .map(|(_, name)| *name)
            .unwrap_or("跟随主题");
        item_stacked(
            ui,
            "强调色",
            "按钮、选中项与焦点所用的颜色",
            |ui| {
                ui.row().w_fill().gap(8.).items_center().children(|ui| {
                    for (accent, name) in theme::ACCENTS {
                        let color = theme::accent(
                            &Settings {
                                accent,
                                ..app.settings.clone()
                            },
                            dark,
                        );
                        if swatch(ui, color, app.settings.accent == accent, name) {
                            app.settings.accent = accent;
                        }
                    }
                    ui.spacer();
                    ui.text(format_args!("当前：{accent_name}"))
                        .text_sm()
                        .muted();
                });
            },
        );
    });
    card(ui, "预览", |ui| {
        let t = ui.theme();
        ui.row()
            .w_fill()
            .px(14.)
            .pt(10.)
            .pb(14.)
            .gap(10.)
            .items_center()
            .children(|ui| {
                ui.button("主要按钮").primary();
                ui.button("次要按钮").outline();
                ui.row()
                    .h(t.control_height)
                    .px(12.)
                    .items_center()
                    .rounded(t.radius)
                    .bg(theme::quiet(t))
                    .border(1, t.border)
                    .children(|ui| {
                        ui.text("面板圆角").text_sm().muted();
                    });
                ui.row()
                    .h(26.)
                    .px(11.)
                    .items_center()
                    .rounded_full()
                    .bg(theme::tint(t))
                    .children(|ui| {
                        ui.text("胶囊").text_sm().text_color(theme::accent_ink(t));
                    });
            });
    });
    card(ui, "排版与尺寸", |ui| {
        slider_row(
            ui,
            "界面字号",
            "正文与控件的大小，12 – 18 像素",
            &mut app.settings.font_size,
            FONT_SIZE,
            1,
            "px",
        );
        item(ui, "界面字体", "重启后生效", |ui| {
            ui.select(&mut app.settings.ui_font, &UI_FONTS).w(200.);
        });
        item(
            ui,
            "等宽字体",
            "请求正文、头部与代码所用的字体；重启后生效",
            |ui| {
                ui.select(&mut app.settings.mono_font, &MONO_FONTS).w(200.);
            },
        );
        item(ui, "界面密度", "控件与行的松紧", |ui| {
            ui.segmented(&mut app.settings.density).children(|group| {
                group.item(Density::Comfortable, "舒适");
                group.item(Density::Compact, "紧凑");
            });
        });
        slider_row(
            ui,
            "圆角弧度",
            "控件、面板与窗口的圆角，0 为直角",
            &mut app.settings.radius,
            RADIUS,
            1,
            "px",
        );
        slider_row(
            ui,
            "活动栏宽度",
            &format!("左侧活动栏的宽度，{} – {} 像素", *RAIL.start(), *RAIL.end()),
            &mut app.settings.rail_width,
            RAIL,
            1,
            "px",
        );
        slider_row(
            ui,
            "侧边栏宽度",
            "请求列表所在面板的宽度，180 – 360 像素",
            &mut app.settings.sidebar_width,
            SIDEBAR,
            1,
            "px",
        );
    });
    card(ui, "窗口", |ui| {
        item(
            ui,
            "界面动效",
            "悬停、切换与弹出的过渡动画",
            |ui| {
                ui.switch(&mut app.settings.motion, "")
                    .aria_label("界面动效");
            },
        );
        item(
            ui,
            "窗口圆角",
            "窗口自绘圆角，并留出阴影边距；对之后打开的窗口生效",
            |ui| {
                ui.switch(&mut app.settings.window_corners, "")
                    .aria_label("窗口圆角");
            },
        );
    });
}

fn requests(ui: &mut Ui<'_>, app: &mut Workspace) {
    card(ui, "新请求的默认值", |ui| {
        item(
            ui,
            "请求超时",
            "等待响应的秒数，1 – 300",
            |ui| {
                ui.number_input(&mut app.settings.default_timeout, TIMEOUT)
                    .w(110.);
            },
        );
        item(
            ui,
            "跟随同源重定向",
            "新请求默认跟随，最多 5 次；跨源跳转保留原始响应",
            |ui| {
                ui.switch(&mut app.settings.follow_redirects, "")
                    .aria_label("跟随同源重定向");
            },
        );
    });
    card(ui, "会话历史", |ui| {
        slider_row(
            ui,
            "保留条数",
            "最近请求与响应的数量，10 – 200；退出时清除",
            &mut app.settings.history_limit,
            HISTORY,
            10,
            "条",
        );
    });
    card(ui, "响应", |ui| {
        item(
            ui,
            "响应面板位置",
            "在请求下方或右侧显示响应；窗口较窄时固定在下方",
            |ui| {
                ui.segmented(&mut app.settings.response_position)
                    .children(|group| {
                        group.item(ResponsePosition::Bottom, "底部");
                        group.item(ResponsePosition::Right, "右侧");
                    });
            },
        );
    });
}

fn workspace(ui: &mut Ui<'_>, app: &mut Workspace) {
    let path = app
        .storage
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|e| e.clone());
    card(ui, "集合", |ui| {
        item(
            ui,
            "显示示例请求",
            "在集合列表中显示内置的示例请求，打开它们不会联网",
            |ui| {
                ui.switch(&mut app.settings.show_examples, "")
                    .aria_label("显示示例请求");
            },
        );
    });
    card(ui, "工作区目录", |ui| {
        item(ui, "当前工作区", &path, |ui| {
            ui.row().gap(8.).children(|ui| {
                if ui.button("选择目录…").outline().clicked() {
                    ui.show_file_dialog(
                        "settings-workspace",
                        FileDialog::open_folder().title("打开或创建工作区"),
                    );
                }
                if ui.button("返回默认工作区").ghost().clicked() {
                    app.switch_workspace(ui, store::path());
                }
            });
        });
        item(
            ui,
            "本地文件",
            "集合与环境以明文 JSON 保存；专用鉴权框里的令牌和密码不会写入文件",
            |_| {},
        );
    });
    if let Some(dir) = ui
        .file_dialog_result("settings-workspace")
        .and_then(|paths| paths.first())
        .cloned()
    {
        app.switch_workspace(ui, Ok(dir.join("zerda.requests.json")));
    }
}

fn capture(ui: &mut Ui<'_>, app: &mut Workspace) {
    let running = app.capture.active();
    card(ui, "本机 HTTP 代理", |ui| {
        item(
            ui,
            "监听端口",
            "在 127.0.0.1 上监听，1024 – 65535；运行时不能更改",
            |ui| {
                ui.number_input(&mut app.settings.proxy_port, PORT)
                    .w(110.)
                    .disabled(running);
            },
        );
        item(
            ui,
            "代理状态",
            "只记录明文 HTTP 的基本信息，不修改系统代理，也不解密 HTTPS",
            |ui| {
                ui.row().gap(10.).items_center().children(|ui| {
                    if running {
                        ui.badge("监听中").success();
                        if ui.button("停止代理").danger().icon(Icon::Stop).clicked() {
                            app.capture.proxy.stop();
                        }
                    } else if ui.button("启动代理").primary().icon(Icon::Play).clicked() {
                        let _guard = app.runtime.enter();
                        let waker = ui.waker();
                        if let Err(e) = app.capture.proxy.start(move || waker.wake()) {
                            ui.toast(e).danger();
                        }
                    }
                });
            },
        );
    });
}

fn about(ui: &mut Ui<'_>, app: &mut Workspace) {
    let command = |key: &str| {
        if cfg!(target_os = "macos") {
            format!("⌘ {key}")
        } else {
            format!("Ctrl + {key}")
        }
    };
    card(ui, "Zerda · 沙狐", |ui| {
        ui.row()
            .w_fill()
            .px(14.)
            .pt(12.)
            .pb(14.)
            .gap(12.)
            .items_center()
            .children(|ui| {
                art::fox(ui);
                ui.column().gap(3.).children(|ui| {
                    ui.text(format_args!("版本 {}", env!("CARGO_PKG_VERSION")))
                        .font_medium();
                    ui.text("耳听八方，循迹千里 · 本地优先的 API 调试工具")
                        .text_sm()
                        .muted();
                });
            });
    });
    card(ui, "快捷键", |ui| {
        for (keys, what) in [
            (command("N"), "新建 HTTP 请求"),
            (command("S"), "保存请求"),
            (SEND_KEYS.to_string(), "发送或连接"),
            (command("W"), "关闭当前标签"),
            (command("I"), "导入 cURL"),
            (command(","), "打开设置"),
        ] {
            item(ui, what, "", |ui| {
                ui.kbd(keys);
            });
        }
    });
    let settings_path = app.settings_path.display().to_string();
    card(ui, "数据", |ui| {
        item(ui, "设置文件", &settings_path, |_| {});
        item(
            ui,
            "集合文件",
            &app.storage
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|e| e.clone()),
            |_| {},
        );
        item(
            ui,
            "文件夹文件",
            &app.storage
                .as_ref()
                .map(|p| store::folder_path(p).display().to_string())
                .unwrap_or_else(|e| e.clone()),
            |_| {},
        );
    });
}
