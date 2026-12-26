use std::fs::File;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Duration;

use cpui::{Color, Context, Offscreen, Snapshot};

use crate::app::{Exchange, Source, Workspace, settings_window};
use crate::ui;
use zerda_http::http::{self, Reply};
use zerda_model::{Body, Check, CheckKind, Draft, Field, Upload};
use zerda_settings::{Accent, Appearance, Palette, ResponsePosition, Settings};
use zerda_store as store;

fn fixture() -> Workspace {
    let dir = tempfile::tempdir().unwrap();
    let mut app =
        Workspace::with_settings(Ok(dir.path().join("requests.json")), Settings::default())
            .unwrap();
    app.settings_path = dir.path().join("settings.json");
    app
}

/// A context for `app` as the preferences ask for it: the application applies them itself on
/// the first frame, so they are set before the context is built.
fn context(app: &mut Workspace, dark: bool, font_size: u32) -> Context {
    app.settings.appearance = if dark {
        Appearance::Dark
    } else {
        Appearance::Light
    };
    app.settings.font_size = font_size;
    Context::new(ui::light(&app.settings))
}

fn store_snapshot(name: &str, snapshot: &Snapshot) {
    let Some(dir) = std::env::var_os("ZERDA_SCREENSHOTS") else {
        return;
    };
    let dir = PathBuf::from(dir);
    let dir = if dir.is_absolute() {
        dir
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(dir)
    };
    let file = File::create(dir.join(format!("{name}.png"))).unwrap();
    let mut encoder = png::Encoder::new(file, snapshot.width, snapshot.height);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    let data: Vec<_> = snapshot
        .pixels
        .iter()
        .flat_map(|p| [(*p >> 16) as u8, (*p >> 8) as u8, *p as u8])
        .collect();
    writer.write_image_data(&data).unwrap();
}

#[test]
fn renders_workspace_at_supported_sizes() {
    for (name, width, height, dark, font_size) in [
        ("light", 1120, 760, false, 14),
        ("dark", 1120, 760, true, 14),
        ("narrow", 760, 560, false, 17),
        ("response", 1024, 680, false, 14),
        ("params", 1220, 800, false, 14),
        ("runner", 1120, 760, false, 14),
        ("runner-small", 760, 560, true, 17),
        ("assertions", 1120, 720, true, 14),
        ("checks-small", 760, 560, false, 17),
        ("multipart", 1120, 720, false, 14),
        ("upload-small", 760, 560, true, 17),
        ("mqtt", 1024, 680, true, 14),
        ("grpc", 760, 560, false, 17),
        ("gql", 1000, 630, true, 14),
        ("env", 1000, 660, false, 14),
        ("env-small", 760, 560, false, 17),
        ("capture-small", 760, 560, true, 17),
        ("collapsed", 960, 650, true, 14),
        ("capture", 1000, 660, false, 14),
        ("traffic", 1060, 720, false, 14),
        ("response-right", 1120, 760, false, 14),
        ("response-right-small", 760, 560, false, 14),
        ("response-right-big", 1220, 800, true, 17),
        ("folded-small", 760, 560, true, 17),
    ] {
        let mut app = fixture();
        if name != "light" {
            let mut saved = vec![Draft::examples()[1].clone(); 40];
            saved[0].name = "创建用户".into();
            saved[0].url = "https://api.example.com/v1/users".into();
            saved[1].name = "更新用户偏好设置和当前显示状态".into();
            saved[1].method = "PATCH".into();
            saved[2] = Draft::examples()[0].clone();
            saved[3].method = "DELETE".into();
            saved[3].name = "删除用户".into();
            if name != "narrow" {
                saved.truncate(5);
            }
            for item in saved.iter_mut().take(4) {
                item.group = "用户服务".into();
            }
            saved[4] = Draft::examples()[2].clone();
            saved[4].group = "开发测试".into();
            app.saved = saved.into_iter().map(std::sync::Arc::new).collect();
            app.filter_saved();
            app.open(Source::Saved(0));
            let text = r#"{"id":42,"name":"Zerda","version":1}"#;
            let json: serde_json::Value = serde_json::from_str(text).unwrap();
            app.history.push_back(Exchange {
                draft: app.tab().draft.clone(),
                result: Ok(Reply {
                    status: http::StatusCode::CREATED,
                    elapsed: Duration::from_millis(128),
                    bytes: text.len(),
                    headers: "content-type: application/json".into(),
                    truncated: false,
                    binary: None,
                    redirects: 0,
                    checks: vec![],
                    text: text.into(),
                    pretty: Some(serde_json::to_string_pretty(&json).unwrap()),
                }),
            });
            app.tab_mut().response = Some(0);
            if name == "response" {
                app.view = crate::app::View::History;
                app.open(Source::History(0));
            }
        }
        match name {
            "assertions" | "checks-small" => {
                use zerda_http::checks::Outcome;
                let tab = app.tab_mut();
                tab.editor = crate::app::Editor::Checks;
                tab.preview = crate::app::Preview::Checks;
                tab.draft.checks = vec![
                    Check {
                        kind: CheckKind::Status,
                        key: "".into(),
                        expected: "201".into(),
                    },
                    Check {
                        kind: CheckKind::Json,
                        key: "/id".into(),
                        expected: "42".into(),
                    },
                    Check {
                        kind: CheckKind::MaxTime,
                        key: "".into(),
                        expected: "100".into(),
                    },
                ];
                app.history[0].result.as_mut().unwrap().checks = vec![
                    Outcome {
                        label: "状态码 · 201".into(),
                        failure: None,
                    },
                    Outcome {
                        label: "JSON /id 等于 · 42".into(),
                        failure: None,
                    },
                    Outcome {
                        label: "耗时上限 (ms) · 100".into(),
                        failure: Some("实际耗时 128 ms".into()),
                    },
                ];
            }
            "multipart" | "upload-small" => {
                let draft = &mut app.tab_mut().draft;
                draft.body = Body::Multipart;
                draft.uploads.push(Upload {
                    key: "avatar".into(),
                    path: Some("/files/zerda.png".into()),
                });
                draft.form[0].key = "user_id".into();
                draft.form[0].value = "{{userId}}".into();
            }
            "runner" | "runner-small" => {
                app.show_runner();
                app.runner.environment = "本地环境".into();
                for (i, row) in app.runner.rows.iter_mut().take(3).enumerate() {
                    row.result = Some(crate::app::Summary {
                        passed: i != 1,
                        status: if i == 1 {
                            "404 · 32 ms".into()
                        } else {
                            "200 · 72 ms".into()
                        },
                        history: Some(0),
                    });
                }
            }
            "params" => {
                app.open(Source::Saved(2));
                app.tab_mut().draft.url = "{{baseUrl}}/users".into();
                app.tab_mut().draft.params.push(Field {
                    key: "limit".into(),
                    value: "20".into(),
                    enabled: true,
                });
                app.tab_mut().response = Some(0);
            }
            "grpc" => app.open(Source::Example(5)),
            "gql" => app.open(Source::Example(2)),
            "mqtt" => app.open(Source::Example(4)),
            "collapsed" => app.sidebar = false,
            "response-right" | "response-right-big" => {
                app.settings.response_position = ResponsePosition::Right
            }
            "response-right-small" => {
                app.settings.response_position = ResponsePosition::Right;
                app.sidebar = false;
            }
            "folded-small" => app.sidebar = false,
            "env" | "env-small" => {
                app.view = crate::app::View::Environments;
                app.environments[0].vars[0] = Field {
                    key: "baseUrl".into(),
                    value: "http://localhost:8080".into(),
                    enabled: true,
                };
            }
            "capture" | "capture-small" => app.view = crate::app::View::Capture,
            "traffic" => {
                app.view = crate::app::View::Capture;
                for (status, method, path, ms) in [
                    (200, "GET", "users", 65),
                    (201, "POST", "users", 125),
                    (404, "GET", "tags", 18),
                ] {
                    app.capture.entries.push_back(zerda_proxy::Entry {
                        status,
                        method: method.into(),
                        target: format!("api.example.com/v1/{path}"),
                        elapsed: Duration::from_millis(ms),
                        request_type: "application/json".into(),
                        response_type: "application/json".into(),
                    });
                }
            }
            _ => {}
        }
        let mut ctx = context(&mut app, dark, font_size);
        let mut target = Offscreen::new(width as f32, height as f32, 1.).unwrap();
        for _ in 0..3 {
            ctx.frame(&mut target, &mut app);
        }
        let snapshot = target.snapshot();
        store_snapshot(name, snapshot);
        let pixel = |x: usize, y: usize| snapshot.pixels[y * width + x];
        // The frame around the shell keeps its margin at every size: nothing reaches the outer
        // rows and columns, and the card holding the view is painted inside it.
        let right = pixel(width - 3, height / 2);
        for y in (30..height - 30).step_by(11) {
            assert_eq!(
                pixel(width - 3, y),
                right,
                "{name} overflows the right gutter at {y}"
            );
        }
        let bottom = pixel(width / 2, height - 3);
        for x in (30..width - 30).step_by(13) {
            assert_eq!(
                pixel(x, height - 3),
                bottom,
                "{name} overflows the bottom gutter at {x}"
            );
        }
        assert_ne!(
            pixel(width - 60, height - 60),
            right,
            "{name} paints no card"
        );
    }
}

fn click(
    ctx: &mut Context,
    target: &mut Offscreen,
    app: &mut Workspace,
    x: f32,
    y: f32,
) -> cpui::FrameOutput {
    ctx.input.pointer = Some((x, y));
    ctx.input.down = true;
    ctx.input.pressed = true;
    ctx.frame(target, app);
    ctx.input.down = false;
    ctx.input.pressed = false;
    ctx.input.released = true;
    let output = ctx.frame(target, app);
    ctx.input.released = false;
    ctx.frame(target, app);
    output
}

/// Carries the pointer from one place to another with the button held, as a drag does.
fn drag(
    ctx: &mut Context,
    target: &mut Offscreen,
    app: &mut Workspace,
    from: (f32, f32),
    to: (f32, f32),
) {
    ctx.input.pointer = Some(from);
    ctx.input.down = true;
    ctx.input.pressed = true;
    ctx.frame(target, app);
    ctx.input.pressed = false;
    ctx.input.pointer = Some((from.0, from.1 + 8.));
    ctx.frame(target, app);
    ctx.input.pointer = Some(to);
    ctx.frame(target, app);
    ctx.input.down = false;
    ctx.input.released = true;
    ctx.frame(target, app);
    ctx.input.released = false;
    ctx.frame(target, app);
}

#[test]
fn selecting_an_example_opens_the_editor_without_sending() {
    let mut app = fixture();
    let mut ctx = context(&mut app, false, 14);
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    ctx.frame(&mut target, &mut app);
    click(&mut ctx, &mut target, &mut app, 240., 313.);
    assert_eq!(app.tab().draft, app.examples[1]);
    assert!(!app.tab().sending());
    assert!(!app.dirty(app.active));
    app.tab_mut().draft.name = "修改后的名称".into();
    click(&mut ctx, &mut target, &mut app, 240., 277.);
    assert_eq!(app.tabs.len(), 2);
    assert_eq!(app.tabs[0].draft.name, "修改后的名称");
    assert!(app.dirty(0));
}

#[test]
fn shortcut_dispatches_once_and_large_response_is_bounded() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut app = fixture();
    app.tab_mut().draft.url = format!("http://{}/bytes", server.local_addr().unwrap());
    let mut ctx = context(&mut app, true, 14);
    let (tx, rx) = std::sync::mpsc::channel();
    ctx.set_waker(cpui::Waker::new(move || {
        let _ = tx.send(());
    }));
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    ctx.frame(&mut target, &mut app);
    ctx.input
        .shortcuts
        .push(cpui::Shortcut::command(cpui::Key::Enter));
    ctx.frame(&mut target, &mut app);
    assert!(app.tab().sending());
    app.send(cpui::Waker::new(|| panic!("duplicate request")));
    let thread = std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut request = [0; 4096];
        assert!(stream.read(&mut request).unwrap() > 0);
        let length = http::PREVIEW_LIMIT + 1;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n"
        )
        .unwrap();
        stream.write_all(&vec![b'a'; length]).unwrap();
    });
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    ctx.input.shortcuts.clear();
    ctx.frame(&mut target, &mut app);
    thread.join().unwrap();
    assert!(!app.busy());
    assert_eq!(app.history.len(), 1);
    let reply = app.history[0].result.as_ref().unwrap();
    assert!(reply.truncated);
    assert_eq!(reply.text.len(), http::PREVIEW_LIMIT);
}

#[test]
fn cancellation_drops_pending_result() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut app = fixture();
    app.tab_mut().draft.url = format!("http://{}/slow", server.local_addr().unwrap());
    app.send(cpui::Waker::new(|| {}));
    app.tab_mut().cancel();
    assert!(!app.tab().sending());
    assert!(app.history.is_empty());
}

#[test]
fn save_dialog_blocks_shortcuts_and_only_writes_on_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("requests.json");
    let mut app = Workspace::with_settings(Ok(path.clone()), Settings::default()).unwrap();
    app.tab_mut().draft.url = "http://127.0.0.1:0/".into();
    app.tab_mut().draft.token = "secret".into();
    app.settings.motion = false;
    let mut ctx = context(&mut app, false, 13);
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    ctx.frame(&mut target, &mut app);
    ctx.input.shortcuts.push(cpui::Shortcut::command('s'));
    ctx.frame(&mut target, &mut app);
    ctx.input.shortcuts.clear();
    ctx.input
        .shortcuts
        .push(cpui::Shortcut::command(cpui::Key::Enter));
    ctx.frame(&mut target, &mut app);
    ctx.input.shortcuts.clear();
    store_snapshot("save", target.snapshot());
    assert!(!app.busy());
    assert!(!app.tab().sending());
    assert!(!path.exists());
    let (tx, rx) = std::sync::mpsc::channel();
    ctx.set_waker(cpui::Waker::new(move || {
        let _ = tx.send(());
    }));
    click(&mut ctx, &mut target, &mut app, 770., 456.);
    rx.recv_timeout(Duration::from_secs(3)).unwrap();
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.saved.len(), 1);
    assert!(!std::fs::read_to_string(&path).unwrap().contains("secret"));
    assert!(cpui::App::close_requested(&mut app, cpui::Window::MAIN));
    app.tab_mut().draft.name = "更新".into();
    assert!(!cpui::App::close_requested(&mut app, cpui::Window::MAIN));
}

#[test]
fn environments_are_explicitly_saved_and_scoped_to_each_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("requests.json");
    let mut app = Workspace::with_settings(Ok(path.clone()), Settings::default()).unwrap();
    assert!(!app.environments_changed());
    app.environments[0].vars[0] = Field {
        key: "baseUrl".into(),
        value: "https://example.org".into(),
        enabled: true,
    };
    assert!(!cpui::App::close_requested(&mut app, cpui::Window::MAIN));
    let env_path = store::environment_path(&path);
    assert!(!env_path.exists());
    store::save(&env_path, &app.environments).unwrap();
    let loaded = Workspace::with_settings(Ok(path), Settings::default()).unwrap();
    assert_eq!(app.environments, loaded.environments);
    assert!(!loaded.environments_changed());
    assert_ne!(
        store::environments(&dir.path().join("other/requests.json")).unwrap(),
        app.environments
    );
    std::fs::write(env_path, "[]").unwrap();
    assert!(store::environments(&dir.path().join("requests.json")).is_err());
}

#[test]
fn simultaneous_requests_keep_each_tabs_response_when_history_moves() {
    let mut app = fixture();
    let (tx, rx) = std::sync::mpsc::channel();
    for url in ["file:///bad", "{{missing}}/url"] {
        app.open(Source::New);
        app.tab_mut().draft.url = url.into();
        let tx = tx.clone();
        app.send(cpui::Waker::new(move || {
            let _ = tx.send(());
        }));
    }
    app.close(0);
    for _ in 0..2 {
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
    }
    let mut ctx = context(&mut app, false, 14);
    let mut target = Offscreen::new(960., 660., 1.).unwrap();
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.history.len(), 2);
    for tab in &app.tabs {
        assert_eq!(tab.draft, app.history[tab.response.unwrap()].draft);
        assert!(!tab.sending());
    }
    app.clear_history();
    assert!(app.tabs.iter().all(|t| t.response.is_none()));
}

#[test]
fn borderless_window_can_be_dragged_from_the_strip() {
    let options = crate::window_options(&Settings::default());
    assert!(!options.decorations && options.resizable);
    let mut app = fixture();
    let mut ctx = context(&mut app, false, 14);
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    ctx.frame(&mut target, &mut app);
    ctx.input.pointer = Some((700., 25.));
    ctx.input.down = true;
    ctx.input.pressed = true;
    ctx.frame(&mut target, &mut app);
    ctx.input.pressed = false;
    ctx.input.pointer = Some((742., 30.));
    assert!(ctx.frame(&mut target, &mut app).drag_window);
}

#[cfg(target_os = "macos")]
#[test]
fn window_controls_stay_in_the_activity_bar_with_the_panel_open_or_folded() {
    let mut app = fixture();
    let mut ctx = context(&mut app, false, 14);
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    ctx.frame(&mut target, &mut app);
    // The buttons sit at the top of the island, wherever the side panel is.
    for sidebar in [true, false] {
        app.sidebar = sidebar;
        ctx.frame(&mut target, &mut app);
        ctx.frame(&mut target, &mut app);
        let close = click(&mut ctx, &mut target, &mut app, 36., 33.);
        assert!(close.request_close && !close.close_window && !close.drag_window);
        assert!(click(&mut ctx, &mut target, &mut app, 56., 33.).minimize_window);
        assert_eq!(
            click(&mut ctx, &mut target, &mut app, 76., 33.).window_maximized,
            Some(true)
        );
    }
}

#[test]
fn activity_bar_switches_views_and_folds_the_panel() {
    use crate::app::{Editor, View};
    let mut app = fixture();
    let mut ctx = context(&mut app, false, 14);
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    ctx.frame(&mut target, &mut app);
    click(&mut ctx, &mut target, &mut app, 54., 160.);
    assert!(app.view == View::Environments);
    click(&mut ctx, &mut target, &mut app, 54., 200.);
    assert!(app.view == View::Capture);
    click(&mut ctx, &mut target, &mut app, 54., 80.);
    assert!(app.view == View::Collection);
    // The view at hand folds its panel away, and another one brings it back.
    click(&mut ctx, &mut target, &mut app, 54., 80.);
    assert!(!app.sidebar && app.view == View::Collection);
    click(&mut ctx, &mut target, &mut app, 54., 120.);
    assert!(app.view == View::History && app.sidebar);
    click(&mut ctx, &mut target, &mut app, 54., 80.);
    assert!(app.view == View::Collection && app.sidebar);
    click(&mut ctx, &mut target, &mut app, 502., 147.);
    assert!(app.tab().editor == Editor::Auth);
    click(&mut ctx, &mut target, &mut app, 668., 147.);
    assert!(app.tab().editor == Editor::Body);
}

#[test]
fn curl_dialog_blocks_send_and_opens_an_independent_unsent_draft() {
    let mut app = fixture();
    app.tab_mut().draft.url = "http://localhost/keep".into();
    app.settings.motion = false;
    let mut ctx = context(&mut app, false, 13);
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    ctx.frame(&mut target, &mut app);
    ctx.input.shortcuts.push(cpui::Shortcut::command('i'));
    ctx.frame(&mut target, &mut app);
    ctx.input.shortcuts.clear();
    app.import_command = "curl 'https://example.org/users?limit=5' \\\n  -H 'Content-Type: application/json' \\\n  --data-raw '{\"name\":\"Zerda\"}'".into();
    ctx.input
        .shortcuts
        .push(cpui::Shortcut::command(cpui::Key::Enter));
    ctx.frame(&mut target, &mut app);
    ctx.input.shortcuts.clear();
    ctx.frame(&mut target, &mut app);
    assert!(!app.tab().sending());
    assert_eq!(app.tabs.len(), 1);
    store_snapshot("import", target.snapshot());
    click(&mut ctx, &mut target, &mut app, 757., 510.);
    assert_eq!(app.tabs.len(), 2);
    assert!(app.import_command.is_empty());
    assert_eq!(app.tabs[0].draft.url, "http://localhost/keep");
    assert_eq!(app.tab().draft.method, "POST");
    assert_eq!(app.tab().draft.params[0].key, "limit");
    assert!(!app.tab().sending());
    assert!(app.history.is_empty());
    assert!(app.dirty(app.active));
}

#[test]
fn invalid_command_does_not_overwrite_pending_edits() {
    let mut app = fixture();
    app.tab_mut().draft.name = "keep".into();
    app.import_command = "curl https://example.org -d @file".into();
    assert!(app.import_curl().is_err());
    assert_eq!(app.tabs.len(), 1);
    assert_eq!(app.tab().draft.name, "keep");
    assert!(!app.import_command.is_empty());
}

#[test]
fn collection_run_uses_environment_snapshot_stops_at_failure_and_tracks_history() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut app = fixture();
    app.environments[0].vars[0] = Field {
        enabled: true,
        key: "base".into(),
        value: format!("http://{}", server.local_addr().unwrap()),
    };
    let mut saved = vec![Draft::examples()[3].clone()];
    saved.extend(["skip", "first", "second", "last"].map(|name| Draft {
        name: name.into(),
        url: format!("{{{{base}}}}/{name}"),
        timeout: 3,
        checks: vec![Check {
            expected: "200".into(),
            ..Default::default()
        }],
        ..Default::default()
    }));
    app.saved = saved.into_iter().map(std::sync::Arc::new).collect();
    app.filter_saved();
    app.show_runner();
    assert_eq!(app.runner.rows.len(), 4);
    app.runner.rows[0].selected = false;
    app.runner.stop_on_failure = true;
    let (tx, rx) = std::sync::mpsc::channel();
    let waker = cpui::Waker::new(move || {
        let _ = tx.send(());
    });
    let mut ctx = context(&mut app, false, 14);
    ctx.set_waker(waker.clone());
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    app.start_run(waker);
    app.environments[0].vars.clear();
    assert!(!cpui::App::close_requested(&mut app, cpui::Window::MAIN));
    app.confirm_exit = false;
    assert_eq!(app.runner.current, Some(1));
    let handler = std::thread::spawn(move || {
        for (name, code) in [("first", 200), ("second", 409)] {
            let (mut stream, _) = server.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut request = [0; 4096];
            let n = stream.read(&mut request).unwrap();
            assert!(String::from_utf8_lossy(&request[..n]).starts_with(&format!("GET /{name} ")));
            write!(
                stream,
                "HTTP/1.1 {code} Result\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
        }
    });
    for _ in 0..2 {
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        ctx.frame(&mut target, &mut app);
    }
    assert!(!app.runner.running());
    assert_eq!(app.history.len(), 2);
    assert!(app.history[1].result.as_ref().unwrap().passed());
    assert_eq!(app.history[0].result.as_ref().unwrap().status, 409);
    handler.join().unwrap();
    assert!(app.runner.rows[0].result.is_none());
    assert_eq!(app.runner.rows[1].result.as_ref().unwrap().history, Some(1));
    assert_eq!(app.runner.rows[2].result.as_ref().unwrap().history, Some(0));
    assert!(app.runner.rows[3].result.is_none());
    app.open(Source::History(0));
    assert!(app.tab().preview == crate::app::Preview::Checks);
    app.clear_history();
    assert!(
        app.runner.rows[1]
            .result
            .as_ref()
            .unwrap()
            .history
            .is_none()
    );
}

#[test]
fn runner_controls_wait_for_confirmation_and_cancel_remaining_jobs() {
    let mut app = fixture();
    app.saved = vec![std::sync::Arc::new(Draft {
        url: "{{missing}}".into(),
        ..Default::default()
    })];
    app.filter_saved();
    app.settings.motion = false;
    let mut ctx = context(&mut app, false, 13);
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    ctx.frame(&mut target, &mut app);
    click(&mut ctx, &mut target, &mut app, 235., 124.);
    assert!(app.view == crate::app::View::Runner);
    click(&mut ctx, &mut target, &mut app, 980., 99.);
    assert!(!app.runner.running());
    assert!(app.history.is_empty());
    store_snapshot("run-confirm", target.snapshot());
    app.start_run(cpui::Waker::new(|| {}));
    assert!(app.runner.running());
    app.runner.stop();
    ctx.frame(&mut target, &mut app);
    assert!(app.history.is_empty());
}

#[test]
fn settings_window_applies_preferences_to_every_window_and_stores_them() {
    let mut app = fixture();
    let mut ctx = context(&mut app, false, 14);
    let window = settings_window();
    ctx.set_windows(window, &[cpui::Window::MAIN, window]);
    let mut target = Offscreen::new(980., 680., 1.).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    store_snapshot("settings", target.snapshot());
    // Colors fade between appearances; without motion the new one is there at once.
    app.settings.motion = false;
    app.settings.radius = 20;
    app.settings.appearance = Appearance::Dark;
    app.settings.default_timeout = 90;
    ctx.frame(&mut target, &mut app);
    assert_eq!(ctx.theme().radius, 20.);
    assert!(ctx.theme().is_dark());
    app.open(Source::New);
    assert_eq!(app.tab().draft.timeout, 90);
    let stored: Settings =
        serde_json::from_str(&std::fs::read_to_string(&app.settings_path).unwrap()).unwrap();
    assert_eq!(stored, app.settings);
    // The settings window closes on its own, without the unsaved work of the main one.
    assert!(cpui::App::close_requested(&mut app, window));
}

#[test]
fn theme_presets_switch_the_whole_look_and_are_stored() {
    let mut app = fixture();
    app.settings.motion = false;
    let mut ctx = context(&mut app, false, 14);
    let window = settings_window();
    ctx.set_windows(window, &[cpui::Window::MAIN, window]);
    let mut target = Offscreen::new(980., 680., 1.).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    // "深海" in the first row of theme cards.
    // "深海" in the first row of theme cards.
    click(&mut ctx, &mut target, &mut app, 500., 295.);
    assert_eq!(app.settings.palette, Palette::Ocean);
    assert_eq!(app.settings.accent, Accent::Palette);
    assert_eq!(ui::theme::preset(&app.settings), Some(1));
    assert_eq!(ctx.theme().accent, Color::hex(0x2563eb));
    // "紫藤" pairs zinc grays with a violet accent.
    click(&mut ctx, &mut target, &mut app, 500., 380.);
    assert_eq!(app.settings.palette, Palette::Zinc);
    assert_eq!(app.settings.accent, Accent::Violet);
    assert_eq!(ui::theme::preset(&app.settings), Some(5));
    assert_eq!(ctx.theme().accent, Color::hex(0x7c3aed));
    let stored: Settings =
        serde_json::from_str(&std::fs::read_to_string(&app.settings_path).unwrap()).unwrap();
    assert_eq!(stored, app.settings);
    // The same presets work in dark mode.
    app.settings.appearance = Appearance::Dark;
    ctx.frame(&mut target, &mut app);
    store_snapshot("settings-dark", target.snapshot());
    assert!(ctx.theme().is_dark());
    assert_eq!(ctx.theme().accent, Color::hex(0xa78bfa));
    // Every window follows: the main window takes the new theme on its next frame.
    app.settings.appearance = Appearance::Light;
    app.settings.palette = Palette::Ocean;
    app.settings.accent = Accent::Palette;
    ctx.set_windows(cpui::Window::MAIN, &[cpui::Window::MAIN, window]);
    let mut main = Offscreen::new(1120., 760., 1.).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut main, &mut app);
    }
    store_snapshot("ocean", main.snapshot());
    assert_eq!(ctx.theme().accent, Color::hex(0x2563eb));
}

#[test]
fn settings_window_fits_its_smallest_size() {
    let mut app = fixture();
    app.settings.motion = false;
    let mut ctx = context(&mut app, false, 14);
    let window = settings_window();
    ctx.set_windows(window, &[cpui::Window::MAIN, window]);
    let (width, height) = (780, 540);
    let mut target = Offscreen::new(width as f32, height as f32, 1.).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    for (index, y) in [114., 150., 186., 222., 258.].into_iter().enumerate() {
        click(&mut ctx, &mut target, &mut app, 60., y);
        let snapshot = target.snapshot();
        if index == 0 {
            store_snapshot("settings-small", snapshot);
        }
        let pixel = |x: usize, y: usize| snapshot.pixels[y * width + x];
        let right = pixel(width - 3, height / 2);
        for y in (30..height - 30).step_by(11) {
            assert_eq!(pixel(width - 3, y), right, "第 {index} 页溢出右边距");
        }
        let bottom = pixel(width / 2, height - 3);
        for x in (30..width - 30).step_by(13) {
            assert_eq!(pixel(x, height - 3), bottom, "第 {index} 页溢出底边距");
        }
    }
}

#[test]
fn command_comma_opens_the_settings_window() {
    let mut app = fixture();
    let mut ctx = context(&mut app, false, 14);
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    ctx.frame(&mut target, &mut app);
    ctx.input.shortcuts.push(cpui::Shortcut::command(','));
    let output = ctx.frame(&mut target, &mut app);
    assert_eq!(output.open_windows.len(), 1);
    assert_eq!(output.open_windows[0].0, settings_window());
    assert!(!output.open_windows[0].1.decorations);
}

#[test]
fn requests_and_folders_are_dragged_into_place_and_stored() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("zerda.requests.json");
    let mut app = Workspace::with_settings(Ok(path.clone()), Settings::default()).unwrap();
    app.settings_path = dir.path().join("settings.json");
    app.saved = ["a", "b", "c"]
        .map(|name| {
            std::sync::Arc::new(Draft {
                name: name.into(),
                url: format!("https://example.org/{name}"),
                ..Draft::default()
            })
        })
        .into();
    app.filter_saved();
    app.open(Source::Saved(0));
    let mut ctx = context(&mut app, false, 14);
    let (tx, rx) = std::sync::mpsc::channel();
    ctx.set_waker(cpui::Waker::new(move || {
        let _ = tx.send(());
    }));
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    for _ in 0..2 {
        ctx.frame(&mut target, &mut app);
    }
    fn names<'a, T: std::borrow::Borrow<Draft> + 'a>(
        saved: impl IntoIterator<Item = &'a T>,
    ) -> String {
        saved
            .into_iter()
            .map(|d| d.borrow().name.as_str())
            .collect::<Vec<_>>()
            .join(",")
    }
    let settle = |ctx: &mut Context, target: &mut Offscreen, app: &mut Workspace| {
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        ctx.frame(target, app);
        assert!(!app.busy());
    };
    let folder = |ctx: &mut Context, target: &mut Offscreen, app: &mut Workspace, name: &str| {
        click(ctx, target, app, 295., 124.);
        app.folder_name = name.into();
        ctx.input.keys.push(cpui::Key::Enter);
        ctx.frame(target, app);
        ctx.input.keys.clear();
        ctx.frame(target, app);
        settle(ctx, target, app);
    };
    // A request dropped below another one takes its place in the list and in the file.
    drag(&mut ctx, &mut target, &mut app, (240., 204.), (240., 285.));
    settle(&mut ctx, &mut target, &mut app);
    assert_eq!(names(&app.saved), "b,c,a");
    assert_eq!(names(&store::read(&path).unwrap()), "b,c,a");
    // The open tab still shows the request that moved.
    assert!(app.tab().source == Source::Saved(2));
    assert!(!app.dirty(app.active));
    // A folder is named in a dialog, and the request dropped on it joins it.
    folder(&mut ctx, &mut target, &mut app, "x");
    assert_eq!(app.folders, ["", "x"]);
    assert_eq!(store::folders(&path), ["x"]);
    drag(&mut ctx, &mut target, &mut app, (240., 276.), (240., 312.));
    settle(&mut ctx, &mut target, &mut app);
    assert_eq!(names(&app.saved), "b,c,a");
    assert_eq!(app.saved[2].group, "x");
    assert_eq!(app.tab().draft.group, "x");
    assert!(!app.dirty(app.active));
    // Folders are dragged among themselves, and keep their order in a workspace opened again.
    folder(&mut ctx, &mut target, &mut app, "y");
    drag(&mut ctx, &mut target, &mut app, (240., 348.), (240., 265.));
    settle(&mut ctx, &mut target, &mut app);
    assert_eq!(app.folders, ["", "y", "x"]);
    let reopened = Workspace::with_settings(Ok(path), Settings::default()).unwrap();
    assert_eq!(reopened.folders, ["", "y", "x"]);
    assert_eq!(names(&reopened.saved), "b,c,a");
    assert_eq!(reopened.saved[2].group, "x");
}

#[test]
fn response_pane_moves_between_the_bottom_and_the_right() {
    let mut app = fixture();
    let mut ctx = context(&mut app, false, 14);
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    ctx.frame(&mut target, &mut app);
    // The button at the end of the response header.
    click(&mut ctx, &mut target, &mut app, 1068., 440.);
    assert_eq!(app.settings.response_position, ResponsePosition::Right);
    for _ in 0..2 {
        ctx.frame(&mut target, &mut app);
    }
    let stored: Settings =
        serde_json::from_str(&std::fs::read_to_string(&app.settings_path).unwrap()).unwrap();
    assert_eq!(stored.response_position, ResponsePosition::Right);
    click(&mut ctx, &mut target, &mut app, 1068., 148.);
    assert_eq!(app.settings.response_position, ResponsePosition::Bottom);
    // A card too narrow for both keeps the response below until the panel is folded away.
    let mut target = Offscreen::new(760., 560., 1.).unwrap();
    app.settings.response_position = ResponsePosition::Right;
    ctx.frame(&mut target, &mut app);
    click(&mut ctx, &mut target, &mut app, 708., 419.);
    assert!(!app.sidebar);
    for _ in 0..2 {
        ctx.frame(&mut target, &mut app);
    }
}

#[test]
fn an_example_request_is_dragged_into_the_collection() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("zerda.requests.json");
    let mut app = Workspace::with_settings(Ok(path.clone()), Settings::default()).unwrap();
    app.settings_path = dir.path().join("settings.json");
    app.saved = vec![std::sync::Arc::new(Draft {
        name: "a".into(),
        url: "https://example.org/a".into(),
        ..Draft::default()
    })];
    app.filter_saved();
    app.open(Source::Saved(0));
    let mut ctx = context(&mut app, false, 14);
    let (tx, rx) = std::sync::mpsc::channel();
    ctx.set_waker(cpui::Waker::new(move || {
        let _ = tx.send(());
    }));
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    for _ in 0..2 {
        ctx.frame(&mut target, &mut app);
    }
    let example = app.examples[0].clone();
    // The first example goes onto the header of the default folder.
    drag(&mut ctx, &mut target, &mut app, (240., 276.), (240., 168.));
    rx.recv_timeout(Duration::from_secs(3)).unwrap();
    ctx.frame(&mut target, &mut app);
    assert!(!app.busy());
    assert_eq!(app.saved.len(), 2);
    assert_eq!(app.saved[0].name, "a");
    assert_eq!(*app.saved[1], example);
    assert_eq!(store::read(&path).unwrap().len(), 2);
    // The example itself stays in the list, and the open tab still shows its own request.
    assert!(app.rows.contains(&crate::app::Row::Example(0)));
    assert!(app.tab().source == Source::Saved(0));
}

#[test]
fn the_activity_bar_switches_between_light_and_dark() {
    let mut app = fixture();
    app.settings.motion = false;
    let mut ctx = context(&mut app, false, 14);
    let mut target = Offscreen::new(1120., 760., 1.).unwrap();
    ctx.frame(&mut target, &mut app);
    assert!(!ctx.theme().is_dark());
    click(&mut ctx, &mut target, &mut app, 54., 672.);
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.settings.appearance, Appearance::Dark);
    assert!(ctx.theme().is_dark());
    click(&mut ctx, &mut target, &mut app, 54., 672.);
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.settings.appearance, Appearance::Light);
    assert!(!ctx.theme().is_dark());
}
