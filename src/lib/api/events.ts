/** 后端事件订阅（docs/04.ipc-api.md §5）。 */
import { emit } from "@tauri-apps/api/event";
import { listenWithCleanup } from "@/lib/tauri-listener";
import { isTauri } from "@/lib/platform";
import type {
  GrpcStreamEvent,
  MqttMessageEvent,
  MqttStatusEvent,
  ProxyEntrySummary,
  ProxyStatus,
  SubscriptionEvent,
  WorkspaceChangedEvent,
  WorkspaceOpenedEvent,
  WsMessageEvent,
  WsStatusEvent,
} from "./types";

/** 主窗口 → 设置窗口：打开设置并跳到指定分区。 */
export const SETTINGS_NAVIGATE_EVENT = "settings://navigate";
/** 设置窗口 → 主窗口：工作区配置（名称 / 代理端口）已写入。 */
export const WORKSPACE_SETTINGS_CHANGED_EVENT = "thread:workspace-settings-changed";

/** 外部编辑 / Git 切换分支后，工作区索引发生变化。 */
export function onWorkspaceChanged(
  cb: (payload: WorkspaceChangedEvent) => void,
): () => void {
  return listenWithCleanup<WorkspaceChangedEvent>("workspace://changed", (event) =>
    cb(event.payload),
  );
}

export function onWorkspaceOpened(
  cb: (payload: WorkspaceOpenedEvent) => void,
): () => void {
  return listenWithCleanup<WorkspaceOpenedEvent>("workspace://opened", (event) =>
    cb(event.payload),
  );
}

export function onWorkspaceClosed(cb: () => void): () => void {
  return listenWithCleanup("workspace://closed", () => cb());
}

export function onConfigChanged(cb: (section: string) => void): () => void {
  return listenWithCleanup<string>("thread:config-changed", (event) =>
    cb(event.payload),
  );
}

/** 请求设置窗口跳转到某个分区（浏览器预览下静默忽略）。 */
export async function emitSettingsNavigate(section: string): Promise<void> {
  if (!isTauri()) return;
  try {
    await emit(SETTINGS_NAVIGATE_EVENT, section);
  } catch {
    /* 设置窗口尚未就绪时忽略 */
  }
}

export function onSettingsNavigate(cb: (section: string) => void): () => void {
  if (!isTauri()) return () => {};
  return listenWithCleanup<string>(SETTINGS_NAVIGATE_EVENT, (event) =>
    cb(event.payload),
  );
}

/** 通知其他窗口：工作区配置已从设置页写入。 */
export async function emitWorkspaceSettingsChanged(): Promise<void> {
  if (!isTauri()) return;
  try {
    await emit(WORKSPACE_SETTINGS_CHANGED_EVENT);
  } catch {
    /* 浏览器预览无 IPC */
  }
}

export function onWorkspaceSettingsChanged(cb: () => void): () => void {
  if (!isTauri()) return () => {};
  return listenWithCleanup(WORKSPACE_SETTINGS_CHANGED_EVENT, () => cb());
}

export function onWsMessage(cb: (payload: WsMessageEvent) => void): () => void {
  return listenWithCleanup<WsMessageEvent>("ws://message", (event) => cb(event.payload));
}

export function onWsStatus(cb: (payload: WsStatusEvent) => void): () => void {
  return listenWithCleanup<WsStatusEvent>("ws://status", (event) => cb(event.payload));
}

export function onGraphqlSubscription(cb: (payload: SubscriptionEvent) => void): () => void {
  return listenWithCleanup<SubscriptionEvent>("graphql://subscription", (event) =>
    cb(event.payload),
  );
}

export function onGrpcStream(cb: (payload: GrpcStreamEvent) => void): () => void {
  return listenWithCleanup<GrpcStreamEvent>("grpc://stream", (event) =>
    cb(event.payload),
  );
}

export function onMqttMessage(cb: (payload: MqttMessageEvent) => void): () => void {
  return listenWithCleanup<MqttMessageEvent>("mqtt://message", (event) =>
    cb(event.payload),
  );
}

export function onMqttStatus(cb: (payload: MqttStatusEvent) => void): () => void {
  return listenWithCleanup<MqttStatusEvent>("mqtt://status", (event) =>
    cb(event.payload),
  );
}

export function onProxyEntry(cb: (payload: ProxyEntrySummary) => void): () => void {
  return listenWithCleanup<ProxyEntrySummary>("proxy://entry", (event) =>
    cb(event.payload),
  );
}

export function onProxyStatus(cb: (payload: ProxyStatus) => void): () => void {
  return listenWithCleanup<ProxyStatus>("proxy://status", (event) =>
    cb(event.payload),
  );
}
