/** 后端事件订阅（docs/04.ipc-api.md §5）。 */
import { listenWithCleanup } from "@/lib/tauri-listener";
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
  return listenWithCleanup<GrpcStreamEvent>("grpc://stream", (event) => cb(event.payload));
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
