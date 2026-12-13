import { useCallback, useEffect, useState } from "react";
import { toast } from "sonner";
import { useNavigate } from "@tanstack/react-router";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  BracesIcon,
  FolderGit2Icon,
  FolderOpenIcon,
  Loader2Icon,
  PlusIcon,
  SendIcon,
  XIcon,
} from "lucide-react";
import { BrandMark } from "@/components/brand-mark";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { WindowTitleBar } from "@/components/window-title-bar";
import {
  appPaths,
  getConfigLoadWarnings,
  sessionForgetWorkspace,
  sessionGet,
} from "@/lib/api";
import type { AppPaths, RecentWorkspace } from "@/lib/api";
import { useAppStore } from "@/stores/app-store";
import { cn } from "@/lib/utils";

type Mode = "create" | "open";

export function WelcomePage() {
  const navigate = useNavigate();
  const { openWorkspace, loading, error, clearError, snapshot } = useAppStore();
  const [recent, setRecent] = useState<RecentWorkspace[]>([]);
  const [mode, setMode] = useState<Mode>("create");
  const [name, setName] = useState("My Workspace");
  const [path, setPath] = useState("");
  const [paths, setPaths] = useState<AppPaths | null>(null);

  const loadSession = useCallback(async () => {
    const session = await sessionGet();
    setRecent(session.recentWorkspaces);
  }, []);

  useEffect(() => {
    void loadSession();
    void getConfigLoadWarnings().then((warnings) => {
      for (const warning of warnings) {
        toast.warning("配置已恢复默认", { description: warning });
      }
    });
    void appPaths().then(setPaths);
  }, [loadSession]);

  // Rust 侧可能在启动时恢复了上次的工作区。
  useEffect(() => {
    if (snapshot) void navigate({ to: "/workspace" });
  }, [snapshot, navigate]);

  const pickDirectory = async () => {
    const selected = await openDialog({ directory: true, multiple: false });
    if (typeof selected === "string") {
      setPath(selected);
    }
  };

  const handleSubmit = async () => {
    clearError();
    await openWorkspace(path, name, mode);
    await navigate({ to: "/workspace" });
  };

  const handleOpenRecent = async (item: RecentWorkspace) => {
    clearError();
    await openWorkspace(item.path, item.name, "open");
    await navigate({ to: "/workspace" });
  };

  const handleForget = async (item: RecentWorkspace) => {
    const session = await sessionForgetWorkspace(item.path);
    setRecent(session.recentWorkspaces);
  };

  return (
    <div data-app-root className="app-shell flex min-h-screen flex-col bg-shell-main text-foreground">
      <WindowTitleBar>
        <span className="title-brand">
          <span className="title-brand-mark">
            <BrandMark className="size-3.5" />
          </span>
          Thread
        </span>
      </WindowTitleBar>

      <div className="welcome-canvas relative flex min-h-0 flex-1 items-center justify-center px-8 py-10">
        <div className="welcome-grid relative z-[1] grid w-full max-w-6xl items-start gap-12 lg:grid-cols-[minmax(0,0.92fr)_minmax(0,1.08fr)]">
          {/* 左：品牌叙事 */}
          <section className="flex flex-col gap-8 pt-2">
            <div className="flex flex-col gap-5">
              <span className="hero-kicker">Local-first API Studio</span>
              <div className="flex flex-col gap-3">
                <h1 className="hero-title">
                  灰<span>线</span>
                </h1>
                <p className="hero-subtitle">
                  草蛇灰线，伏脉千里。集合、请求与环境都是工作区里的普通文件；发送在本机完成，
                  每一次调试都留下可以追溯的线索。
                </p>
              </div>
              <ThreadPreview />
            </div>

            <ul className="flex max-w-md flex-col gap-2.5">
              <Feature
                index="01"
                icon={FolderGit2Icon}
                title="工作区即仓库"
                detail="JSON 文件可直接用 Git 跟踪、diff 与评审。"
              />
              <Feature
                index="02"
                icon={BracesIcon}
                title="环境变量"
                detail="用 {{variable}} 切换环境，机密值留在本地。"
              />
              <Feature
                index="03"
                icon={SendIcon}
                title="多协议请求闭环"
                detail="HTTP / GraphQL / WebSocket / gRPC / MQTT，编辑、发送、看响应。"
              />
            </ul>

            {paths ? (
              <footer className="flex max-w-md flex-col gap-1 border-t border-border pt-4 text-[11px] text-muted-foreground">
                <span className="truncate" title={paths.dataDir}>
                  本地数据 · {paths.dataDir}
                </span>
                <span className="truncate" title={paths.configFile}>
                  配置 · {paths.configFile}
                </span>
              </footer>
            ) : null}
          </section>

          {/* 右：工作区入口 */}
          <section className="flex flex-col gap-4">
            <div className="surface-card launch-card flex flex-col gap-5">
              <header className="flex items-start justify-between gap-4">
                <div className="flex flex-col gap-1">
                  <p className="section-label">Workspace</p>
                  <h2 className="text-lg font-semibold tracking-tight">开始一条新的线索</h2>
                </div>
                <span className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-primary/10 text-primary">
                  <BrandMark className="size-5" />
                </span>
              </header>

              <div className="segmented" role="tablist" aria-label="工作区模式">
                <button
                  type="button"
                  role="tab"
                  aria-selected={mode === "create"}
                  className={cn(mode === "create" && "is-active")}
                  onClick={() => setMode("create")}
                >
                  <span className="inline-flex items-center gap-1.5">
                    <PlusIcon className="size-3.5" />
                    新建工作区
                  </span>
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={mode === "open"}
                  className={cn(mode === "open" && "is-active")}
                  onClick={() => setMode("open")}
                >
                  <span className="inline-flex items-center gap-1.5">
                    <FolderOpenIcon className="size-3.5" />
                    打开工作区
                  </span>
                </button>
              </div>

              <div className="flex flex-col gap-3.5">
                {mode === "create" ? (
                  <label className="flex flex-col">
                    <span className="field-label">工作区名称</span>
                    <Input
                      value={name}
                      onChange={(event) => setName(event.target.value)}
                      placeholder="My Workspace"
                    />
                  </label>
                ) : null}

                <label className="flex flex-col">
                  <span className="field-label">
                    {mode === "create" ? "存放目录" : "工作区目录"}
                  </span>
                  <div className="flex gap-2">
                    <Input
                      className="font-mono text-xs"
                      value={path}
                      onChange={(event) => setPath(event.target.value)}
                      placeholder="/Users/you/workspaces/my-api"
                    />
                    <Button variant="outline" onClick={pickDirectory}>
                      选择…
                    </Button>
                  </div>
                  <span className="mt-1.5 text-[11px] text-muted-foreground">
                    目录里会生成 thread.workspace.json、集合与 environments。
                  </span>
                </label>
              </div>

              {error ? (
                <p className="rounded-lg border border-destructive/25 bg-destructive/10 px-3 py-2 text-xs text-destructive">
                  {error}
                </p>
              ) : null}

              <Button
                className="launch-button"
                onClick={handleSubmit}
                disabled={loading || !path.trim() || (mode === "create" && !name.trim())}
              >
                {loading ? <Loader2Icon data-icon="inline-start" className="animate-spin" /> : null}
                {mode === "create" ? "创建并打开" : "打开工作区"}
              </Button>
            </div>

            <div className="surface-card flex flex-col gap-2 p-4">
              <div className="flex items-center justify-between px-1 pb-1">
                <h2 className="text-sm font-semibold">最近打开</h2>
                <span className="section-label">{recent.length} Recent</span>
              </div>

              {recent.length === 0 ? (
                <p className="rounded-lg border border-dashed border-border px-3 py-4 text-center text-xs text-muted-foreground">
                  还没有打开过工作区。创建或打开一个，线索会留在这里。
                </p>
              ) : (
                <ul className="flex flex-col gap-0.5">
                  {recent.map((item) => (
                    <li key={item.path}>
                      <div className="recent-row group">
                        <span className="recent-icon">
                          <FolderOpenIcon className="size-4" />
                        </span>
                        <button
                          type="button"
                          className="min-w-0 flex-1 text-left"
                          onClick={() => void handleOpenRecent(item)}
                        >
                          <span className="block truncate text-sm font-medium">{item.name}</span>
                          <span className="block truncate font-mono text-[11px] text-muted-foreground">
                            {item.path}
                          </span>
                        </button>
                        <Button
                          variant="ghost"
                          size="icon-xs"
                          className="opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100"
                          title="从列表移除"
                          onClick={() => void handleForget(item)}
                        >
                          <XIcon />
                        </Button>
                      </div>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </section>
        </div>
      </div>
    </div>
  );
}

function ThreadPreview() {
  const path =
    "M4 52 C 46 52, 52 22, 92 22 S 138 58, 178 58 S 222 18, 262 18 S 306 48, 356 48";

  return (
    <svg className="hero-thread" viewBox="0 0 360 76" fill="none" aria-hidden>
      <defs>
        <linearGradient id="thread-gradient" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0%" stopColor="var(--primary)" />
          <stop offset="100%" stopColor="var(--signal)" />
        </linearGradient>
      </defs>
      <path className="thread-base" d={path} />
      <path className="thread-flow" d={path} />
      <circle className="thread-node" cx="4" cy="52" r="3" />
      <circle className="thread-node" cx="356" cy="48" r="3" />
    </svg>
  );
}

function Feature({
  index,
  icon: Icon,
  title,
  detail,
}: {
  index: string;
  icon: typeof SendIcon;
  title: string;
  detail: string;
}) {
  return (
    <li className="feature-card">
      <span className="feature-icon">
        <Icon className="size-4" />
      </span>
      <span className="flex min-w-0 flex-col gap-1">
        <span className="flex items-center gap-2">
          <span className="feature-index">{index}</span>
          <span className="text-sm font-medium">{title}</span>
        </span>
        <span className="text-xs leading-relaxed text-muted-foreground">{detail}</span>
      </span>
    </li>
  );
}
