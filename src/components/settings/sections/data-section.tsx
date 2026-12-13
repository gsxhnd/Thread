import { useQuery } from "@tanstack/react-query";
import { CopyIcon, TriangleAlertIcon } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { appPaths, getConfigLoadWarnings } from "@/lib/api";
import { SettingsGroup, SettingsInfo, SettingsSection } from "../settings-ui";

/** 数据与存储：配置文件、本地数据目录与两者的边界说明。 */
export function DataSection() {
  const { data: paths } = useQuery({ queryKey: ["app-paths"], queryFn: appPaths });
  const { data: warnings = [] } = useQuery({
    queryKey: ["config-load-warnings"],
    queryFn: getConfigLoadWarnings,
    staleTime: Infinity,
  });

  const copy = async (value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      toast.success("已复制到剪贴板");
    } catch {
      toast.error("复制失败，请手动选择路径");
    }
  };

  const rows: { label: string; value?: string; hint: string }[] = [
    { label: "配置文件", value: paths?.configFile, hint: "config.toml：应用设置、主题、布局、抓包偏好" },
    { label: "配置目录", value: paths?.configDir, hint: "配置与最近工作区记录所在目录" },
    { label: "本地数据", value: paths?.dataDir, hint: "历史、大响应体、机密变量值、抓包数据" },
    { label: "数据库", value: paths?.dbFile, hint: "SQLite 文件（本地运行数据）" },
    { label: "日志", value: paths?.logDir, hint: "运行日志目录" },
  ];

  return (
    <SettingsSection
      title="数据与存储"
      description="Thread 是 local-first 工具：工作区文件是真相，其余运行数据只保存在本机。"
    >
      {warnings.length > 0 ? (
        <SettingsGroup title="配置加载警告">
          <div className="settings-callout is-warning">
            <TriangleAlertIcon className="mt-0.5 size-3.5 shrink-0" />
            <div className="flex flex-col gap-1">
              {warnings.map((warning) => (
                <span key={warning}>{warning}</span>
              ))}
            </div>
          </div>
        </SettingsGroup>
      ) : null}

      <SettingsGroup title="位置">
        {rows.map((row) => (
          <SettingsInfo
            key={row.label}
            label={row.label}
            value={
              <span className="flex flex-col gap-0.5">
                <span className="break-all">{row.value ?? "-"}</span>
                <span className="font-sans text-[11px] text-muted-foreground">{row.hint}</span>
              </span>
            }
            mono
            action={
              row.value ? (
                <Button
                  variant="ghost"
                  size="icon-xs"
                  title="复制路径"
                  onClick={() => void copy(row.value as string)}
                >
                  <CopyIcon />
                </Button>
              ) : null
            }
          />
        ))}
      </SettingsGroup>

      <SettingsGroup title="什么进 Git，什么不进">
        <div className="settings-prose">
          <p>
            <span className="font-medium text-foreground">工作区文件（可 Git 跟踪）：</span>
            集合、请求、环境变量名与普通变量值、thread.workspace.json。
          </p>
          <p>
            <span className="font-medium text-foreground">本地数据（不进 Git）：</span>
            请求历史、大响应体、机密变量值、抓包会话与 CA 私钥。
          </p>
          <p>
            导出 HAR 或分享集合前请检查其中的 Headers、Cookie 与正文，避免泄露凭据。
          </p>
        </div>
      </SettingsGroup>
    </SettingsSection>
  );
}
