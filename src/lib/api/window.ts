/** 窗口管理：打开独立设置窗口。 */
import { invokeCmd } from "./client";
import { emitSettingsNavigate } from "./events";

/**
 * 显示并聚焦独立的设置窗口（Tauri 内；浏览器预览时静默忽略）。
 *
 * 传入 `section` 时先广播一个跳转事件，设置窗口收到后切到对应分区。
 */
export async function openSettingsWindow(section?: string): Promise<void> {
  if (section) await emitSettingsNavigate(section);
  await invokeCmd("settings_window_open");
}
