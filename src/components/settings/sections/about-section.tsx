import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { isTauri } from "@/lib/platform";
import { SettingsGroup, SettingsInfo, SettingsSection } from "../settings-ui";

/** 关于：版本与设置存放位置的总览。 */
export function AboutSection() {
  const [version, setVersion] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauri()) return;
    void getVersion()
      .then(setVersion)
      .catch(() => setVersion(null));
  }, []);

  return (
    <SettingsSection title="关于" description="Thread / 灰线 —— 追踪每一条请求的脉络。">
      <SettingsGroup title="应用">
        <SettingsInfo label="名称" value="Thread / 灰线" />
        <SettingsInfo label="版本" value={version ?? "开发构建"} mono />
        <SettingsInfo
          label="形态"
          value="local-first 的跨平台 API 开发与调试工具：请求测试 + 抓包代理"
        />
      </SettingsGroup>

      <SettingsGroup title="设置都存在哪里">
        <div className="settings-prose">
          <p>
            <span className="font-medium text-foreground">config.toml：</span>
            应用级设置 —— 外观主题、请求默认值、历史保留、抓包偏好、最近工作区与界面布局。
          </p>
          <p>
            <span className="font-medium text-foreground">thread.workspace.json：</span>
            工作区级设置 —— 工作区名称、抓包代理端口、激活环境。
          </p>
          <p>
            请求与集合可以覆盖应用默认值：请求设置 → 集合设置 → 应用默认值，逐级继承。
          </p>
        </div>
      </SettingsGroup>
    </SettingsSection>
  );
}
