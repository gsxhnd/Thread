/** 抓包代理与本地 CA 证书 IPC 封装。 */
import { invokeCmd } from "./client";
import type {
  CaInfo,
  CaptureSettings,
  ProxyEntryDetail,
  ProxyEntrySummary,
  ProxySessionSummary,
  ProxyStatus,
} from "./types";

export function proxyStatus(): Promise<ProxyStatus> {
  return invokeCmd("proxy_status");
}

export function proxyStart(input?: {
  port?: number;
  settings?: CaptureSettings;
}): Promise<ProxyStatus> {
  return invokeCmd("proxy_start", input ?? {});
}

export function proxyStop(): Promise<ProxyStatus> {
  return invokeCmd("proxy_stop");
}

export function proxyPause(paused: boolean): Promise<ProxyStatus> {
  return invokeCmd("proxy_pause", { paused });
}

export function proxyEntries(sessionId?: string | null): Promise<ProxyEntrySummary[]> {
  return invokeCmd("proxy_entries", { sessionId: sessionId ?? null });
}

export function proxyEntry(id: string): Promise<ProxyEntryDetail | null> {
  return invokeCmd("proxy_entry", { id });
}

export function proxyClear(sessionId?: string | null): Promise<void> {
  return invokeCmd("proxy_clear", { sessionId: sessionId ?? null });
}

export function proxySessions(): Promise<ProxySessionSummary[]> {
  return invokeCmd("proxy_sessions");
}

export function proxyDeleteSession(sessionId: string): Promise<void> {
  return invokeCmd("proxy_delete_session", { sessionId });
}

export function proxySettingsGet(): Promise<CaptureSettings> {
  return invokeCmd("proxy_settings_get");
}

export function proxySettingsSet(settings: CaptureSettings): Promise<CaptureSettings> {
  return invokeCmd("proxy_settings_set", { settings });
}

export function certificateInfo(): Promise<CaInfo> {
  return invokeCmd("certificate_info");
}

export function certificateExport(path: string): Promise<string> {
  return invokeCmd("certificate_export", { path });
}

export function certificateRegenerate(): Promise<CaInfo> {
  return invokeCmd("certificate_regenerate");
}
