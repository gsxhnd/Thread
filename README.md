# Thread / 灰线

> 草蛇灰线，伏脉千里 —— 追踪每一条请求的脉络。

**Thread** 是一款 local-first 的跨平台 API 开发与调试工具，集 **请求测试**（Postman）与 **抓包代理**（Proxyman）于一体。

## 特性

- 多协议请求测试：HTTP / gRPC / WebSocket / GraphQL / MQTT
- 系统级网络抓包代理（HTTP/HTTPS，显式配置端口；不解密时原样转发 CONNECT）
- 请求集合管理、环境变量、机密变量本地存储
- cURL、Postman Collection v2.1、OpenAPI 3.x、HAR 导入/导出
- 工作区目录级备份/恢复
- 本地优先，数据安全可控
- 跨平台：macOS / Windows / Linux

## 当前状态

阶段 0（重构基线）、阶段 1（HTTP MVP）、阶段 2 的 GraphQL / WebSocket / gRPC / MQTT 以及阶段 3 的显式 HTTP/HTTPS 代理均已可用（系统代理自动配置仍未做）。工作区文件为真相（可 Git 跟踪），请求闭环、环境变量、历史、代理控制台与 CA 证书管理均可使用。

阶段 6 正在推进：cURL、Postman Collection v2.1、OpenAPI 3.x 与 HAR 的 HTTP 导入/导出已接入（OpenAPI 可导入 JSON/YAML、导出 JSON；HAR 可导入请求及导出选中的本地历史）。工作区目录级备份/恢复已接入（不含 Git 历史及本机历史/代理/密钥数据）。多平台 Release 工作流使用 Tauri 打包草稿，工件未签名/公证。自动更新和升级兼容仍待完成。Postman 导入会清除可识别的凭据字段；HAR 可能包含敏感 Headers、Cookie 和正文，分享前应检查。

**UI 为 Tauri v2 + React 19 + TypeScript**。Rust 领域层与 UI 通过 Tauri command/event 桥接；Cargo workspace：

- `crates/core`（`thread-core`）：纯领域层，无 UI 依赖
- `crates/mqtt_codec`：MQTT 3.1.1 / 5.0 编解码
- `src-tauri`（`thread` 二进制）：Tauri 后端，暴露 command 并转发代理/长连接事件
- `src`：React 前端（Vite、shadcn/ui、Monaco、Zustand、TanStack Router/Query）

## 技术栈

Rust · Tauri v2 · React 19 · TypeScript · Vite · shadcn/ui · Monaco Editor · Zustand · TanStack Router/Query · tokio · hyper（代理） · rcgen + rustls（MITM CA） · SQLite（本地运行数据）

## 开发

```bash
# 安装前端依赖
npm ci

# Rust 侧验证前先构建前端资源（tauri::generate_context! 编译期读取 dist/）
npm run web:build

# 运行桌面应用（启动 Vite + Tauri）
npm run dev

# 仅构建前端
npm run web:build

# 前端类型检查
npm run typecheck

# Rust 侧验证
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 打包（Tauri bundle）
npm run build
```

系统依赖（Tauri WebView）：

- **macOS**：Xcode Command Line Tools。
- **Linux**：`webkit2gtk-4.1`、`libgtk-3-dev`、`libappindicator3-dev`、`librsvg2-dev`、`libssl-dev`、`pkg-config` 等（Tauri v2 常规依赖）。
- **Windows**：WebView2 Runtime（Windows 10/11 自带）与 MSVC 工具链。

## 文档

详见 [docs/](docs/) 目录。

## License

[MIT](LICENSE)
