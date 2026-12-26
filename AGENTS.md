# Zerda / 沙狐 — agent notes

Native desktop API client (HTTP, GraphQL, WebSocket, MQTT, gRPC + local HTTP capture proxy) built with Rust and CPUI 0.4.3.

## Check the repo state before trusting history or docs

- The working tree is a **CPUI Rust app**. `git HEAD` still tracks the previous **Tauri + React** app (`src-tauri/`, `src/`, `docs/`, `package.json`): those paths are deleted-but-unstaged and `crates/zerda*` are untracked. Run `git status` first; do not "restore" the Tauri files or follow `git show HEAD:README.md` / `docs/`.
- `.workbuddy/memory/*.md` and `.agents/skills/{tauri-v2,shadcn,vercel-react-best-practices}` describe that old app — not current guidance.
- Remote is still `gsxhnd/Thread.git` although the project was renamed Zerda.

## Commands (all verified)

Root `Cargo.toml` sets `default-members = ["crates/zerda"]`, so a bare `cargo test` only runs the app's tests — use `--workspace` like CI does. Always pass `--locked`; `Cargo.lock` is committed.

```sh
cargo run --locked                      # run the app
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo build --locked
```

- CI (`.github/workflows/ci.yml`) runs exactly that order, on **macos-latest only**, with `-D warnings` — keep clippy clean.
- Single test: app tests live in the binary → `cargo test --locked -p zerda --bin zerda <name>` (session orchestration lives in `src/app/live.rs` with its own `tests` module); protocol tests → `cargo test --locked -p zerda-grpc --test grpc_flow`, `cargo test --locked -p zerda-http --test http_workflow`, `cargo test --locked -p zerda-http --test requests`, `cargo test --locked -p zerda-graphql --test discovery`.
- UI screenshots: `ZERDA_SCREENSHOTS=target cargo test --locked -p zerda --bin zerda` writes ~27 PNGs into `target/` (relative paths resolve from the repo root; the directory must exist). Read the PNGs to review UI changes.
- Toolchain: edition 2024 + resolver 3; `mise.toml` pins `rust = "latest"`. No `rustfmt.toml`/`clippy.toml`, so defaults apply.

## Architecture

| Crate | Role |
| --- | --- |
| `zerda` | Only crate that depends on cpui. `src/app/` = state, tabs, background jobs, capture list, session orchestration (`live.rs`); `src/ui/` = immediate-mode views. |
| `zerda-model` | Request and environment types, including serde rules for session-only fields. No storage or settings dependency. |
| `zerda-settings` | Application preferences, defaults and validation. No storage or model dependency. |
| `zerda-store` | Local paths, JSON persistence and atomic writes for models and settings. Network crates don't depend on it at runtime. |
| `zerda-net` | Network foundation only: shared error type, lock helper, IDs, timestamps and the rustls provider (`tls`; `test-tls` is dev-only). No protocol code, no dependency on protocol crates. |
| `zerda-http` | HTTP client, uploads, checks, cURL, GraphQL POST encoding and bounded response reads. |
| `zerda-graphql` | Schema discovery via `zerda-http`, field completion and subscriptions. |
| `zerda-websocket` | WebSocket sessions and reconnects. |
| `zerda-mqtt` | MQTT sessions, transport, keep-alive and QoS over `mqtt_codec`. |
| `zerda-grpc` | Dynamic gRPC descriptors, reflection and all four call modes. |
| `zerda-proxy` | Loopback HTTP forwarding and metadata queue. |
| `mqtt_codec` | MQTT 3.1.1 / 5.0 codec. Standalone: own version/edition, does **not** use workspace deps. |

- Immediate mode: `impl App for Workspace { fn ui(&mut self, ui: &mut Ui) }` rebuilds the whole interface each frame and widgets return results in place. Never block in `ui()`.
- Async work runs on `Workspace.runtime` (tokio, 3 worker threads) via `app/job.rs::Job` (oneshot + `AbortHandle`, aborts on drop); results are polled inside `ui()`. Background threads request a redraw with `cpui::Waker`.
- Live sessions push log lines through a `Sink` (200-line ring, 32 KiB per line) and notify the app by callback, so they are testable headless.
- cpui 0.4.3 ships no packaged docs: read `~/.cargo/registry/src/*/cpui-0.4.3/src` and `examples/{catalog,gallery}.rs` for the API. The `cpui-desktop-ui` skill covers this user's CPUI apps.

## Gotchas

- `crates/zerda/src/tests.rs` drives the UI headless via `cpui::{Context, Offscreen}` with **hardcoded click coordinates** and pixel assertions (outer gutter / overflow at several window sizes). Layout changes — sidebar widths (`ui/sidebar.rs::width`), theme colors, padding — break `renders_workspace_at_supported_sizes` and the click tests; update the coordinates in the same change.
- Tests never touch the network: they bind `127.0.0.1:0` and hand-write HTTP/gRPC servers (no `protoc`). Keep it that way; example drafts in `zerda-model/src/lib.rs` point at httpbin.org etc. but are only data.
- Credentials and session-only paths must stay out of saved files: `Draft::{token, cookie, file}`, `Connection::password` and `Upload::path` are `#[serde(skip)]`, and a test asserts a saved collection does not contain the token. Do not make them serializable or write secrets into `requests.json` / `zerda.environments.json`.
- Storage: default `~/.config/zerda/requests.json`; a chosen workspace directory uses `zerda.requests.json` + `zerda.environments.json` (`store::environment_path`) + `zerda.folders.json` (`store::folder_path`: folder order and empty folders; missing or unreadable falls back to the folders the requests name). An empty environment list is treated as an error.
- The proxy is plain HTTP only (no CONNECT, no TLS interception) and listens on `127.0.0.1:8888` by default; `Capture::start` returns an error if that port is taken (tests set `port = 0` for an ephemeral one).
- User-facing strings, error messages and most comments are Chinese — match that.
