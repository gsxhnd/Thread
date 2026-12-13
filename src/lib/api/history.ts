/** 请求历史 IPC 封装（本地数据，不进 Git）。 */
import { invokeCmd } from "./client";
import type { HistoryDetail, HistoryPage, HistorySummary, RequestDetail } from "./types";

export function historyList(input?: {
  protocol?: string;
  limit?: number;
  offset?: number;
}): Promise<HistoryPage> {
  return invokeCmd("history_list", input ?? {});
}

export function historyGet(id: string): Promise<HistoryDetail> {
  return invokeCmd("history_get", { id });
}

export function historyDelete(id: string): Promise<void> {
  return invokeCmd("history_delete", { id });
}

export function historyClear(
  beforeTimestamp?: number,
): Promise<{ deletedCount: number }> {
  return invokeCmd("history_clear", { beforeTimestamp });
}

export function historySaveToCollection(input: {
  id: string;
  collectionPath: string;
  name?: string;
}): Promise<RequestDetail> {
  return invokeCmd("history_save_to_collection", input);
}

export function historyForRequest(input: {
  requestPath: string;
  limit?: number;
}): Promise<HistorySummary[]> {
  return invokeCmd("history_for_request", input);
}

export function historyLatestForRequest(input: {
  requestPath: string;
  limit?: number;
}): Promise<HistoryDetail | null> {
  return invokeCmd("history_latest_for_request", input);
}

export function historyClearForRequest(input: {
  requestPath: string;
}): Promise<{ deletedCount: number }> {
  return invokeCmd("history_clear_for_request", input);
}

export function historyExportHar(input: {
  ids: string[];
  destination?: string | null;
}): Promise<{ path?: string | null; text: string }> {
  return invokeCmd("history_export_har", input);
}
