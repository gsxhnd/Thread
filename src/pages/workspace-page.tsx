import { useEffect } from "react";
import { useNavigate } from "@tanstack/react-router";
import { useQueryClient } from "@tanstack/react-query";
import { LogOutIcon, ShieldAlertIcon } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { WindowTitleBar } from "@/components/window-title-bar";
import {
  onConfigChanged,
  onWorkspaceChanged,
  onWorkspaceOpened,
  onWorkspaceSettingsChanged,
} from "@/lib/api";
import { startProtocolSessions } from "@/lib/protocol-session";
import { useAppStore } from "@/stores/app-store";
import { useTabsStore } from "@/stores/tabs-store";
import { useUiStore } from "@/stores/ui-store";
import { Sidebar } from "@/components/workspace/sidebar";
import { EnvironmentSwitcher, WorkspaceSwitcher } from "@/components/workspace/switchers";
import { RequestWorkspace } from "@/components/request/request-workspace";
import { HistoryView } from "@/components/history/history-view";
import { EnvironmentsView } from "@/components/environment/environments-view";
import { ProxyView } from "@/components/proxy/proxy-view";

/** 工作区外壳：标题栏 + 侧边栏 + 主区域（请求 / 历史 / 环境 / 抓包）。 */
export function WorkspacePage() {
  const queryClient = useQueryClient();
  const snapshot = useAppStore((state) => state.snapshot);
  const refresh = useAppStore((state) => state.refresh);
  const closeWorkspace = useAppStore((state) => state.closeWorkspace);
  const view = useUiStore((state) => state.view);
  const navigate = useNavigate();
  const warnings = snapshot?.index.warnings ?? [];

  useEffect(() => startProtocolSessions(), []);

  // 外部修改 / Git 切换分支：后端轮询到变化后推送事件，这里重新拉取索引。
  useEffect(
    () =>
      onWorkspaceChanged((payload) => {
        void refresh();
        toast.info(
          `工作区文件已变化（${payload.requestCount} 个请求 / ${payload.collectionCount} 个集合），已刷新`,
        );
      }),
    [refresh],
  );

  // 设置窗口写入 config.toml（应用设置 / 抓包偏好 / 主题）后同步缓存。
  useEffect(
    () =>
      onConfigChanged(() => {
        void queryClient.invalidateQueries({ queryKey: ["app-settings"] });
        void queryClient.invalidateQueries({ queryKey: ["proxy-settings"] });
        void queryClient.invalidateQueries({ queryKey: ["certificate-info"] });
      }),
    [queryClient],
  );

  // 设置窗口写入工作区配置（名称 / 代理端口）后重新拉取快照。
  useEffect(() => onWorkspaceSettingsChanged(() => void refresh()), [refresh]);

  // 设置窗口里恢复备份会打开另一个工作区：主窗口跟着切换。
  useEffect(
    () =>
      onWorkspaceOpened(() => {
        useTabsStore.getState().closeAll();
        void useAppStore.getState().bootstrap();
      }),
    [],
  );

  // 关闭工作区后回到欢迎页（路由守卫只在导航时检查）。
  useEffect(() => {
    if (!snapshot) void navigate({ to: "/" });
  }, [snapshot, navigate]);

  if (!snapshot) return null;

  const handleClose = async () => {
    useTabsStore.getState().closeAll();
    useUiStore.getState().reset();
    await closeWorkspace();
  };

  return (
    <div data-app-root className="app-shell flex h-screen flex-col bg-shell-main text-foreground">
      <WindowTitleBar
        trailing={
          <>
            <EnvironmentSwitcher />
            <Button
              variant="ghost"
              size="icon-xs"
              title="关闭工作区"
              onClick={() => void handleClose()}
            >
              <LogOutIcon />
            </Button>
          </>
        }
      >
        <div data-no-drag className="pointer-events-auto flex min-w-0 items-center">
          <WorkspaceSwitcher className="workspace-switcher" />
        </div>
      </WindowTitleBar>

      {warnings.length > 0 ? (
        <div className="workspace-notice flex items-start gap-2 px-3 py-1.5 text-[11px] text-notice-foreground">
          <ShieldAlertIcon className="mt-0.5 size-3.5 shrink-0" />
          <span className="min-w-0 flex-1">
            {warnings.slice(0, 3).join(" · ")}
            {warnings.length > 3 ? ` …（共 ${warnings.length} 条）` : ""}
          </span>
        </div>
      ) : null}

      <div className="flex min-h-0 flex-1">
        <Sidebar />
        <main className="workspace-main flex min-w-0 flex-1 flex-col">
          {view === "request" ? <RequestWorkspace /> : null}
          {view === "history" ? <HistoryView /> : null}
          {view === "environments" ? <EnvironmentsView /> : null}
          {view === "proxy" ? <ProxyView /> : null}
        </main>
      </div>
    </div>
  );
}
