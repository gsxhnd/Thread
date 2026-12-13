/** 工作区导入/导出、备份恢复、代码生成。 */
import { invokeCmd } from "./client";
import type {
  BackupResult,
  ExportResult,
  ImportResult,
  RestoreResult,
} from "./types";

export function collectionImportPostman(input: {
  parentPath?: string | null;
  source?: string;
  filePath?: string;
}): Promise<ImportResult> {
  return invokeCmd("collection_import_postman", input);
}

export function collectionImportOpenapi(input: {
  parentPath?: string | null;
  source?: string;
  filePath?: string;
}): Promise<ImportResult> {
  return invokeCmd("collection_import_openapi", input);
}

export function collectionImportHar(input: {
  parentPath?: string | null;
  source?: string;
  filePath?: string;
}): Promise<ImportResult> {
  return invokeCmd("collection_import_har", input);
}

export function collectionImportCurl(input: {
  parentPath?: string | null;
  name?: string;
  command: string;
}): Promise<ImportResult> {
  return invokeCmd("collection_import_curl", input);
}

export function collectionExportPostman(input: {
  path: string;
  destination?: string | null;
}): Promise<ExportResult> {
  return invokeCmd("collection_export_postman", input);
}

export function collectionExportOpenapi(input: {
  path: string;
  destination?: string | null;
}): Promise<ExportResult> {
  return invokeCmd("collection_export_openapi", input);
}

export function workspaceBackup(destinationParent: string): Promise<BackupResult> {
  return invokeCmd("workspace_backup", { destinationParent });
}

export function workspaceRestore(input: {
  backupPath: string;
  destinationParent: string;
}): Promise<RestoreResult> {
  return invokeCmd("workspace_restore", input);
}

export function httpCodegen(input: {
  config: import("./types").HttpRequestConfig;
  language?: string;
}): Promise<string> {
  return invokeCmd("http_codegen", input);
}

export function httpExportCurl(input: {
  config: import("./types").HttpRequestConfig;
}): Promise<string> {
  return invokeCmd("http_export_curl", input);
}
