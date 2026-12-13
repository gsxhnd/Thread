import { getCurrentWindow } from "@tauri-apps/api/window";
import { SettingsIcon, XIcon } from "lucide-react";
import { Button } from "@/components/ui/button";
import { WindowTitleBar } from "@/components/window-title-bar";
import { SettingsView } from "@/components/settings/settings-view";
import { isTauri } from "@/lib/platform";

/** 独立设置窗口：自带平台适配的标题栏，无软件名与 logo。 */
export function SettingsWindowPage() {
  const handleClose = () => {
    if (isTauri()) void getCurrentWindow().close();
  };

  return (
    <div data-app-root className="app-shell flex h-screen flex-col bg-shell-main text-foreground">
      <WindowTitleBar
        trailing={
          <Button
            variant="ghost"
            size="icon-xs"
            title="关闭设置"
            onClick={handleClose}
          >
            <XIcon />
          </Button>
        }
      >
        <div className="flex items-center gap-2 text-xs font-medium text-muted-foreground">
          <SettingsIcon className="size-3.5" />
          设置
        </div>
      </WindowTitleBar>
      <main className="workspace-main flex min-h-0 flex-1 flex-col">
        <SettingsView />
      </main>
    </div>
  );
}
