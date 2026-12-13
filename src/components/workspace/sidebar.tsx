import { useState } from "react";
import {
  FolderPlusIcon,
  HistoryIcon,
  PanelLeftCloseIcon,
  PanelLeftOpenIcon,
  RadioIcon,
  RefreshCwIcon,
  SearchIcon,
  SendIcon,
  ServerIcon,
  SettingsIcon,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { collectionCreate, openSettingsWindow } from "@/lib/api";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/app-store";
import { useUiStore, type WorkspaceView } from "@/stores/ui-store";
import { CollectionTree } from "./collection-tree";
import { PromptDialog } from "./prompt-dialog";
import { WorkspaceActions } from "./workspace-actions";

const NAV_ITEMS: { view: WorkspaceView; label: string; icon: typeof SendIcon }[] = [
  { view: "request", label: "集合", icon: SendIcon },
  { view: "history", label: "历史", icon: HistoryIcon },
  { view: "environments", label: "环境", icon: ServerIcon },
  { view: "proxy", label: "抓包", icon: RadioIcon },
];


/**
 * 左侧外壳：窄图标轨 + 内容面板（Postman 布局）。
 *
 * 图标轨始终可见，负责切换视图；面板只在「集合」视图展开，其余视图让出宽度
 * 给主区域（与 Postman 在 Settings / Monitor 下的表现一致）。
 */
export function Sidebar() {
  const snapshot = useAppStore((state) => state.snapshot);
  const refresh = useAppStore((state) => state.refresh);
  const view = useUiStore((state) => state.view);
  const setView = useUiStore((state) => state.setView);
  const search = useUiStore((state) => state.search);
  const setSearch = useUiStore((state) => state.setSearch);
  const collapsed = useUiStore((state) => state.sidebarCollapsed);
  const toggleSidebar = useUiStore((state) => state.toggleSidebar);
  const [creating, setCreating] = useState(false);
  const [refreshing, setRefreshing] = useState(false);

  if (!snapshot) return null;

  const handleRefresh = async () => {
    setRefreshing(true);
    try {
      await refresh();
      toast.success("已重新扫描工作区");
    } finally {
      setRefreshing(false);
    }
  };

  const panelVisible = view === "request" && !collapsed;

  // 面板只在「集合」视图下有意义：其他视图下点击开合先切回集合视图。
  const handleTogglePanel = () => {
    if (view !== "request") {
      setView("request");
      useUiStore.getState().setSidebarCollapsed(false);
      return;
    }
    toggleSidebar();
  };

  return (
    <div className="app-sidebar flex shrink-0">
      <IconRail
        view={view}
        onSelect={setView}
        panelVisible={panelVisible}
        onTogglePanel={handleTogglePanel}
        refreshing={refreshing}
        onRefresh={() => void handleRefresh()}
      />

      {panelVisible ? (
        <aside className="collection-panel flex shrink-0 flex-col border-r border-border bg-shell-primary">
          <div className="panel-heading flex shrink-0 items-center gap-1">
            <span className="min-w-0 flex-1 truncate text-[11px] font-medium tracking-wide text-muted-foreground uppercase">
              集合
            </span>
            <span className="text-[11px] text-muted-foreground tabular-nums">
              {snapshot.index.requestCount}
            </span>
            <WorkspaceActions />
            <Button
              variant="ghost"
              size="icon-xs"
              title="收起面板"
              onClick={toggleSidebar}
            >
              <PanelLeftCloseIcon />
            </Button>
          </div>

          <div className="flex items-center gap-1.5 px-3 pb-2">
            <div className="relative min-w-0 flex-1">
              <SearchIcon className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground" />
              <Input
                value={search}
                onChange={(event) => setSearch(event.target.value)}
                placeholder="搜索请求、URL"
                className="sidebar-search h-7 pl-7 text-xs"
              />
            </div>
            <Button
              variant="outline"
              size="icon-sm"
              title="新建集合"
              onClick={() => setCreating(true)}
            >
              <FolderPlusIcon />
            </Button>
          </div>

          <div className="tree-scroll min-h-0 flex-1 overflow-y-auto pb-2">
            <CollectionTree />
          </div>
        </aside>
      ) : null}

      {creating ? <NewCollectionDialog onOpenChange={setCreating} /> : null}
    </div>
  );
}

type RailProps = {
  view: WorkspaceView;
  onSelect: (view: WorkspaceView) => void;
  panelVisible: boolean;
  onTogglePanel: () => void;
  refreshing: boolean;
  onRefresh: () => void;
};

/** 最左侧的深色窄轨：主导航 + 底部工具项。 */
function IconRail({
  view,
  onSelect,
  panelVisible,
  onTogglePanel,
  refreshing,
  onRefresh,
}: RailProps) {
  return (
    <nav
      aria-label="主导航"
      className="nav-rail flex shrink-0 flex-col items-center border-r border-border bg-shell-rail"
    >
      {NAV_ITEMS.map((item) => (
        <RailButton
          key={item.view}
          label={item.label}
          icon={item.icon}
          active={view === item.view}
          onClick={() => onSelect(item.view)}
        />
      ))}

      <div className="mt-auto flex flex-col items-center gap-1">
        <div className="rail-divider" />
        <RailButton
          label="设置"
          icon={SettingsIcon}
          active={false}
          onClick={() => void openSettingsWindow().catch(() => {
            // 浏览器预览无 Tauri IPC：不阻塞交互。
          })}
        />
        <RailButton
          label="重新扫描工作区"
          icon={RefreshCwIcon}
          active={false}
          spinning={refreshing}
          onClick={onRefresh}
        />
        <RailButton
          label={panelVisible ? "收起面板" : "展开面板"}
          icon={panelVisible ? PanelLeftCloseIcon : PanelLeftOpenIcon}
          active={false}
          onClick={onTogglePanel}
        />
      </div>
    </nav>
  );
}

function RailButton({
  label,
  icon: Icon,
  active,
  spinning,
  onClick,
}: {
  label: string;
  icon: typeof SendIcon;
  active: boolean;
  spinning?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      title={label}
      aria-label={label}
      data-active={active}
      onClick={onClick}
      className={cn(
        "rail-item rail-button relative flex items-center justify-center",
        active && "is-active",
      )}
    >
      <Icon className={cn("size-4", spinning && "animate-spin")} />
    </button>
  );
}

function NewCollectionDialog({ onOpenChange }: { onOpenChange: (open: boolean) => void }) {
  const refresh = useAppStore((state) => state.refresh);

  return (
    <PromptDialog
      open
      title="新建集合"
      label="集合名称"
      confirmText="创建"
      defaultValue="New Collection"
      onOpenChange={(open) => {
        if (!open) onOpenChange(false);
      }}
      onConfirm={async (value) => {
        await collectionCreate({ name: value });
        await refresh();
      }}
    />
  );
}
