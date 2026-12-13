/**
 * 主题：写入 `config.toml` 的 `appearance` 分区，并在所有窗口之间同步。
 *
 * next-themes 只把主题存在当前 webview 的 localStorage 里，而设置页是独立窗口，
 * 因此这里额外落一份到配置文件，并通过事件广播让其他窗口即时跟随。
 */
import { emit } from "@tauri-apps/api/event";
import { getConfigSection, setConfigSection } from "@/lib/api";
import { listenWithCleanup } from "@/lib/tauri-listener";
import { isTauri } from "@/lib/platform";

export type ThemeChoice = "system" | "light" | "dark";

const APPEARANCE_SECTION = "appearance";
const THEME_CHANGED_EVENT = "thread:theme-changed";

export function isThemeChoice(value: unknown): value is ThemeChoice {
  return value === "system" || value === "light" || value === "dark";
}

/** 读取已保存的主题；没有或损坏时返回 null（交给 next-themes 默认值）。 */
export async function readStoredTheme(): Promise<ThemeChoice | null> {
  if (!isTauri()) return null;
  try {
    const raw = await getConfigSection(APPEARANCE_SECTION);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as { theme?: unknown };
    return isThemeChoice(parsed.theme) ? parsed.theme : null;
  } catch {
    return null;
  }
}

/** 持久化主题并通知其他窗口。 */
export async function persistTheme(theme: ThemeChoice): Promise<void> {
  if (!isTauri()) return;
  await setConfigSection(APPEARANCE_SECTION, JSON.stringify({ theme }));
  try {
    await emit(THEME_CHANGED_EVENT, theme);
  } catch {
    /* 其他窗口未就绪时忽略 */
  }
}

/** 订阅其他窗口的主题变更。 */
export function onThemeChanged(cb: (theme: ThemeChoice) => void): () => void {
  if (!isTauri()) return () => {};
  return listenWithCleanup<ThemeChoice>(THEME_CHANGED_EVENT, (event) => {
    if (isThemeChoice(event.payload)) cb(event.payload);
  });
}
