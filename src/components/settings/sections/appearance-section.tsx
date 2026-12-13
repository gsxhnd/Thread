import { useEffect, useState } from "react";
import { useTheme } from "next-themes";
import { MonitorIcon, MoonIcon, SunIcon } from "lucide-react";
import { toast } from "sonner";
import { persistTheme, type ThemeChoice } from "@/lib/theme";
import { SettingsGroup, SettingsSection } from "../settings-ui";

const OPTIONS: {
  value: ThemeChoice;
  label: string;
  hint: string;
  icon: typeof SunIcon;
}[] = [
  { value: "system", label: "跟随系统", hint: "与操作系统外观保持一致", icon: MonitorIcon },
  { value: "light", label: "浅色", hint: "暖白纸面，适合白天", icon: SunIcon },
  { value: "dark", label: "深色", hint: "石墨底色，适合长时间调试", icon: MoonIcon },
];

/** 外观：主题（写入 config.toml 的 appearance 分区，跨窗口同步）。 */
export function AppearanceSection() {
  const { theme, setTheme } = useTheme();
  const [mounted, setMounted] = useState(false);

  // next-themes 在挂载前拿不到真实值，避免 hydration 闪烁。
  useEffect(() => setMounted(true), []);

  const current: ThemeChoice = mounted && (theme === "light" || theme === "dark") ? theme : "system";

  const choose = (next: ThemeChoice) => {
    setTheme(next);
    void persistTheme(next).catch((error) => {
      toast.error(error instanceof Error ? error.message : String(error));
    });
  };

  return (
    <SettingsSection
      title="外观"
      description="主题立即生效，并写入 config.toml 的 appearance 分区；所有窗口会同步跟随。"
    >
      <SettingsGroup title="主题">
        <div className="settings-theme-grid">
          {OPTIONS.map((option) => {
            const Icon = option.icon;
            return (
              <button
                key={option.value}
                type="button"
                data-active={current === option.value}
                aria-pressed={current === option.value}
                className="settings-theme-card"
                onClick={() => choose(option.value)}
              >
                <span className="settings-theme-preview" data-theme={option.value} aria-hidden>
                  <span className="is-rail" />
                  <span className="is-main">
                    <i />
                    <i />
                    <i />
                  </span>
                </span>
                <span className="settings-theme-label">
                  <Icon className="size-3.5" />
                  {option.label}
                </span>
                <span className="settings-theme-hint">{option.hint}</span>
              </button>
            );
          })}
        </div>
      </SettingsGroup>

      <SettingsGroup title="说明">
        <p className="settings-note">
          界面布局（上次打开的视图、集合面板是否展开）保存在 config.toml 的 ui_layout
          分区；编辑器配色跟随主题自动切换。
        </p>
      </SettingsGroup>
    </SettingsSection>
  );
}
