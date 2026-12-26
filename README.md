# Zerda / 沙狐

Zerda 是用 Rust 和 CPUI 0.4.3 构建的原生桌面 API 调试工具。用同一个工作区管理 HTTP、GraphQL、WebSocket、MQTT 和 gRPC 请求，也可以启动本机 HTTP 调试代理。

## 启动

安装稳定版 Rust 和系统构建工具后，在仓库根目录运行：

```sh
cargo run --locked
```

点击标签栏的 **+** 选择协议，或在「集合」面板中打开示例。打开示例不会自动联网。HTTP 和 GraphQL 示例使用公共测试服务，请勿发送真实凭据。其他示例默认指向本机，需要有对应的服务在运行。

- **多标签**：各标签可独立编辑、发送或停止请求。拖动分隔线调整编辑区和响应区的大小。响应面板可以放在请求的下方或右侧，用响应标题栏右端的按钮切换。点击「保存」填写请求名和文件夹，已有请求可以另存为副本。
- **活动栏**：最左侧的活动栏在集合、历史、环境和抓包之间切换，面板内容随之变化。再点一次当前项可收起面板，收起后点标签栏的侧栏图标展开。
- **请求列表**：请求按文件夹分组，列表上方可新建文件夹，文件夹的「⋯」菜单可重命名、上移、下移和删除（其中的请求回到默认集合）。拖拽请求可调整顺序或移入其他文件夹，拖拽文件夹可调整它们的先后；右键请求也可上移、下移、移到指定文件夹或从集合中删除。
- **快捷键**：macOS 使用 `⌘ N` 新建 HTTP 请求、`⌘ S` 保存、`⌘ Enter` 发送或连接、`⌘ W` 关闭当前标签、`⌘ ,` 打开设置。其他系统使用 `Ctrl`。
- **环境**：从左侧「环境变量」添加键值对，在请求中用 `{{baseUrl}}/users` 这样的表达式引用。右上角选择当前环境。发送时替换一次，缺少变量会提示错误。
- **窗口**：拖动顶部标签栏空白处移动窗口，双击执行系统标题栏操作，拖动边缘缩放。macOS 的关闭、最小化和缩放按钮位于左上角，Windows 和 Linux 的窗口按钮位于右上角。窗口自绘圆角并留出一圈透明边距给阴影；最大化时四角贴边。
- **外观**：活动栏底部可切换浅色、深色和跟随系统；面板右上角的按钮收起面板。
- **设置**：点击活动栏底部的齿轮，或按 `⌘ ,`，在独立窗口中调整全部偏好。改动即时生效，并写入 `~/.config/zerda/settings.json`。

## 设置

设置窗口分五个分区，左侧切换，右侧逐项调整：

| 分区 | 内容 |
| --- | --- |
| 外观 | 外观模式、界面字号（12–18 px）、圆角弧度（0–20 px，控件、面板与窗口随之变化）、界面动效、窗口圆角，以及当前弧度下的控件预览 |
| 请求 | 新请求的默认超时与是否跟随同源重定向、会话历史保留条数（10–200）、响应面板位置（底部或右侧） |
| 工作区 | 是否显示示例请求、当前工作区目录 |
| 抓包 | 本机 HTTP 代理的监听端口与启停 |
| 关于 | 版本、快捷键、设置文件、集合文件与文件夹文件的位置 |

窗口圆角在窗口创建时确定，所以对之后打开的窗口生效；关闭后新窗口恢复直角并铺满。偏好文件无法读取时回退到默认值，不会阻止启动。

## 协议

| 类型 | 用法 |
| --- | --- |
| HTTP / HTTPS | 在地址栏左侧选择方法。支持查询参数、请求头、JSON、文本、URL 编码表单、Bearer、Basic 和请求头形式的 API Key。可设置 1–300 秒超时，默认 30 秒。保留 3xx 原始响应。 |
| GraphQL | 通过 POST 发送查询和变更，在右侧编辑 JSON 变量。点「获取 Schema」后，在查询中定位光标并点「字段补全」。以 `subscription` 开头的操作会通过 `graphql-transport-ws` 订阅；请输入 HTTP(S) 地址，应用会转换为 WS(S)。 |
| WebSocket | 填入 `ws://` 或 `wss://` 地址，可配置握手请求头和自动重连。连接后发送文本或 Base64 编码的二进制消息。 |
| MQTT | 支持 MQTT 3.1.1 和 5.0，可用 `mqtt://`、`mqtts://`、`ws://` 或 `wss://`。在连接设置中填写 Client ID 和凭据，连接后按主题订阅、取消订阅或发布，支持 QoS 0–2 及保留消息。 |
| gRPC | 输入 `localhost:50051` 或 `https://` 地址。加载本地 `.proto`，或将路径留空并请求服务反射。选择服务和方法，填入 JSON 消息。支持一元、服务端流、客户端流、双向流和 Metadata。客户端流可继续发送消息并结束写入。 |

HTTP 和 GraphQL POST 的响应预览最多保留前 512 KiB。完整且不超过 64 KiB 的 JSON 对象和数组可切换格式化视图与原文，格式化结果也受预览上限约束。历史记录保留最近 50 次 HTTP / GraphQL POST 请求和响应，退出时清除。重新发送时使用当前环境。其他协议在各自标签中显示会话日志。

## 本地文件和凭据

默认集合位于 `~/.config/zerda/requests.json`。点击侧栏顶部的工作区名称并选择目录后，集合保存在该目录的 `zerda.requests.json`。环境需单独点击「保存环境」并确认，文件名为同目录下的 `zerda.environments.json`。文件夹的顺序和空文件夹保存在同目录下的 `zerda.folders.json`。重启后打开默认工作区。

**本地文件是明文 JSON。** 专用认证框里的令牌、API Key 值和密码不会写入请求文件。手动填写的 URL、请求头、正文和已保存的环境变量可能包含敏感信息。复制 cURL 会将解析后的请求和凭据放入剪贴板，分享前请检查。

## 本地 HTTP 代理

在活动栏打开「抓包」并启动代理，然后将测试客户端的 HTTP 代理指向「抓包」面板中显示的地址。默认监听 `127.0.0.1:8888`，不更改系统设置。只处理明文 HTTP，拒绝 CONNECT，不安装证书，不解密 HTTPS。

代理在内存中显示最近 200 条记录，包括方法、主机、路径、状态码、耗时和内容类型。记录不含查询串、完整请求头和正文，路径本身仍可能有敏感信息。请求体上限 2 MiB，响应体上限 8 MiB，单次连接超时 60 秒。

## 开发与检查

根目录的 `Cargo.toml` 统一管理工作区和共享依赖。默认成员是 `crates/zerda`，所以在根目录执行 `cargo run --locked` 即可启动应用。所有 Rust 源码和测试都位于 `crates/`。

| Crate | 职责 |
| --- | --- |
| `zerda` | 原生窗口与应用入口。`src/ui/` 包含窗口控制、主题和各个视图；`src/app/` 管理标签、工作区、后台任务和抓包列表。 |
| `zerda-model` | 请求草稿、协议、认证、断言、环境变量及其序列化规则。 |
| `zerda-settings` | 应用偏好、默认值和取值范围校验。 |
| `zerda-store` | 集合、环境、文件夹和偏好文件的路径、JSON 读写与原子替换。 |
| `zerda-net` | 网络基础库：公共错误类型、会话标识、时间戳、锁辅助函数和按需启用的 TLS 配置。不包含任何协议实现。 |
| `zerda-http` | HTTP(S) 请求构建与发送、上传、响应预览、断言和 cURL 导入导出。 |
| `zerda-graphql` | 通过 `zerda-http` 获取 Schema，提供字段补全与 `graphql-transport-ws` 订阅。 |
| `zerda-websocket` | WebSocket 连接、收发、重连和状态回调。 |
| `zerda-mqtt` | MQTT 连接、保活、QoS 确认和订阅管理。 |
| `zerda-grpc` | 本地协议定义、服务反射、动态消息和四种 gRPC 调用模式。 |
| `zerda-proxy` | 本地 HTTP 转发、元数据采集和队列。 |
| `mqtt_codec` | MQTT 3.1.1 / 5.0 报文编解码。 |

只有 `zerda` 依赖 CPUI。`zerda-model` 和 `zerda-settings` 相互独立，均不读写文件。`zerda-store` 依赖两者，负责持久化。`zerda-net` 只提供网络基础类型，不依赖任何协议库。协议库只依赖 `zerda-net` 和 `zerda-model`，不依赖桌面偏好和存储；HTTP 的文件导出集成测试通过开发依赖使用 `zerda-store`。

桌面应用直接调用各协议库：`zerda_http::{http, checks, curl}`、`zerda_graphql`、`zerda_websocket`、`zerda_mqtt`、`zerda_grpc`。会话编排在 `zerda/src/app/live.rs`，它把草稿转换为协议操作、汇集会话事件并管理取消。各协议库可以脱离窗口单独构建和测试。

### 网络模块和依赖

- `zerda-http/src/http/request.rs` 把草稿和环境变量转换为 `http::Request`。构建请求和导出 cURL 都不需要连接池。`transport.rs` 通过 Hyper 和 `hyper-util` 复用连接，`hyper-rustls` 校验 HTTPS 证书并协商 HTTP/2，`tower-http` 解压 gzip。
- `zerda-http/src/http/uploads.rs` 按段发送文件和 multipart 正文。普通请求可选择跟随最多 5 次同源重定向；文件流只发送一次。修改传输逻辑时可运行 `cargo test --locked -p zerda-http --test http_workflow`。
- GraphQL POST 的编码由 `zerda-http` 完成。`zerda-graphql` 通过 `http::fetch_limited` 获取 Schema，不跟随重定向。普通预览限制为 512 KiB，Schema 限制为 8 MiB，均按解压后的字节数计算。运行 `cargo test --locked -p zerda-graphql --test discovery` 检查边界。
- `zerda-mqtt/src/transport.rs` 处理 TCP、TLS、WebSocket，`packets.rs` 负责协议版本转换和报文确认。MQTT 和 GraphQL 各自直接用 `tokio-tungstenite` 处理协议握手，不依赖 `zerda-websocket` 的通用会话管理。
- `zerda-grpc` 使用 `tonic` 的 `channel` 和 TLS 功能。`server`、`router` 只供测试服务器使用。`protox` 用于运行时读取本地 `.proto`，`prost-reflect` 用于动态消息与 JSON 的转换。运行 `cargo test --locked -p zerda-grpc --test grpc_flow` 验证四种调用模式。

检查应用在当前平台使用的依赖时，运行 `cargo tree --locked -p zerda -e normal`；加 `-d` 查找重复版本，加 `-i 包名` 查找引入方。`Cargo.lock` 也包含其他平台和测试依赖。

### 本地检查

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo build --locked
```

在 macOS 或 Linux 上运行 `ZERDA_SCREENSHOTS=target cargo test --locked -p zerda --bin zerda` 可将 CPUI 离屏截图写入 `target/`。

## License

[MIT](LICENSE)
