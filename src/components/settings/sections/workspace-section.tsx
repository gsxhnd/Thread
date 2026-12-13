import { useEffect, useMemo, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  ArchiveRestoreIcon,
  DownloadCloudIcon,
  FolderOpenIcon,
  XIcon,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  emitWorkspaceSettingsChanged,
  sessionForgetWorkspace,
  sessionGet,
  workspaceBackup,
  workspaceRestore,
  workspaceUpdateSettings,
} from "@/lib/api";
import { formatBytes, formatRelativeTime } from "@/lib/format";
import { activeEnvironmentPath, useAppStore } from "@/stores/app-store";
import { useSettingsStore } from "../settings-store";
import {
  SettingsGroup,
  SettingsInfo,
  SettingsRow,
  SettingsSaveBar,
  SettingsSection,
} from "../settings-ui";

const SECTION_ID = "workspace" as const;

type Draft = { name: string; port: string };

/** 工作区：名称、代理端口、概览、最近工作区与备份恢复（thread.workspace.json）。 */
export function WorkspaceSection() {
  const queryClient = useQueryClient();
  const snapshot = useAppStore((state) => state.snapshot);
  const setSnapshot = useAppStore((state) => state.setSnapshot);
  const setDirty = useSettingsStore((state) => state.setDirty);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [saving, setSaving] = useState(false);
  const [busy, setBusy] = useState<"backup" | "restore" | null>(null);

  const { data: session } = useQuery({
    queryKey: ["session"],
    queryFn: sessionGet,
  });

  useEffect(() => {
    if (!snapshot) {
      setDraft(null);
      return;
    }
    setDraft({
      name: snapshot.config.name,
      port: String(snapshot.config.proxy.port),
    });
  }, [snapshot]);

  const baseline = useMemo<Draft | null>(
    () =>
      snapshot
        ? { name: snapshot.config.name, port: String(snapshot.config.proxy.port) }
        : null,
    [snapshot],
  );

  const dirty = !!draft && !!baseline && JSON.stringify(draft) !== JSON.stringify(baseline);

  useEffect(() => {
    setDirty(SECTION_ID, dirty);
    return () => setDirty(SECTION_ID, false);
  }, [dirty, setDirty]);

  const handleSave = async () => {
    if (!draft || !snapshot) return;
    const name = draft.name.trim();
    if (!name) {
      toast.error("工作区名称不能为空");
      return;
    }
    setSaving(true);
    try {
      const next = await workspaceUpdateSettings({
        name,
        proxy: {
          port: Math.min(65535, Math.max(0, Math.trunc(Number(draft.port) || 0))),
          autoStart: snapshot.config.proxy.autoStart,
        },
      });
      setSnapshot(next);
      await emitWorkspaceSettingsChanged();
      toast.success("已写入 thread.workspace.json");
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    } finally {
      setSaving(false);
    }
  };

  const handleBackup = async () => {
    const destination = await openDialog({ directory: true, multiple: false });
    if (typeof destination !== "string") return;
    setBusy("backup");
    try {
      const result = await workspaceBackup(destination);
      toast.success(
        `已备份 ${result.fileCount} 个文件（${formatBytes(result.totalBytes)}）到 ${result.path}`,
      );
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(null);
    }
  };

  const handleRestore = async () => {
    const backupPath = await openDialog({ directory: true, multiple: false });
    if (typeof backupPath !== "string") return;
    const destinationParent = await openDialog({ directory: true, multiple: false });
    if (typeof destinationParent !== "string") return;
    setBusy("restore");
    try {
      const result = await workspaceRestore({ backupPath, destinationParent });
      await useAppStore.getState().bootstrap();
      await queryClient.invalidateQueries({ queryKey: ["session"] });
      toast.success(`已恢复 ${result.fileCount} 个文件到 ${result.workspacePath}`);
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(null);
    }
  };

  const handleForget = async (path: string) => {
    try {
      await sessionForgetWorkspace(path);
      await queryClient.invalidateQueries({ queryKey: ["session"] });
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    }
  };

  const activeEnvironment = snapshot
    ? snapshot.index.environments.find(
        (environment) => environment.path === activeEnvironmentPath(snapshot),
      )
    : undefined;

  return (
    <SettingsSection
      title="工作区"
      description="集合、请求、环境都是工作区里的 JSON 文件（可 Git 跟踪）；这里的设置写入 thread.workspace.json。"
    >
      {snapshot && draft ? (
        <>
          <SettingsGroup title="基础">
            <SettingsRow
              title="工作区名称"
              description="显示在标题栏与工作区切换器中。"
              control={
                <Input
                  className="settings-text"
                  value={draft.name}
                  onChange={(event) => setDraft({ ...draft, name: event.target.value })}
                />
              }
            />
            <SettingsRow
              title="抓包代理端口"
              description="抓包代理监听的本机端口；0 表示启动时随机选择空闲端口。"
              control={
                <Input
                  type="number"
                  min={0}
                  max={65535}
                  className="settings-number"
                  value={draft.port}
                  onChange={(event) => setDraft({ ...draft, port: event.target.value })}
                />
              }
            />
          </SettingsGroup>

          <SettingsGroup title="概览">
            <SettingsInfo label="工作区目录" value={snapshot.index.root} mono />
            <SettingsInfo
              label="内容"
              value={`集合 ${snapshot.index.collectionCount} 个 · 请求 ${snapshot.index.requestCount} 个 · 环境 ${snapshot.index.environments.length} 个`}
            />
            <SettingsInfo
              label="激活环境"
              value={activeEnvironment ? activeEnvironment.name : "未激活"}
            />
            <SettingsInfo label="索引摘要" value={snapshot.index.digest} mono />
          </SettingsGroup>

          <SettingsGroup
            title="备份与恢复"
            description="备份只包含工作区文件，不含本机历史、抓包数据与机密变量值。恢复会生成一个新的同级工作区，不会覆盖现有目录。"
          >
            <SettingsRow
              title="备份工作区"
              description="选择一个目标文件夹，Thread 会在其中创建带时间戳的备份目录。"
              control={
                <Button
                  variant="outline"
                  size="sm"
                  disabled={busy !== null}
                  onClick={() => void handleBackup()}
                >
                  <DownloadCloudIcon /> 备份…
                </Button>
              }
            />
            <SettingsRow
              title="从备份恢复"
              description="依次选择备份目录与目标文件夹，恢复后会自动打开恢复出的工作区。"
              control={
                <Button
                  variant="outline"
                  size="sm"
                  disabled={busy !== null}
                  onClick={() => void handleRestore()}
                >
                  <ArchiveRestoreIcon /> 恢复…
                </Button>
              }
            />
          </SettingsGroup>
        </>
      ) : (
        <SettingsGroup>
          <div className="settings-empty">
            <FolderOpenIcon className="size-5" />
            <div>
              <p className="text-sm font-medium">尚未打开工作区</p>
              <p className="text-xs text-muted-foreground">
                在主窗口打开或新建工作区后，这里会显示名称、代理端口与备份选项。
              </p>
            </div>
          </div>
        </SettingsGroup>
      )}

      <SettingsGroup
        title="最近打开的工作区"
        description="仅用于欢迎页的快捷入口；移除记录不会删除磁盘上的文件。"
      >
        {session && session.recentWorkspaces.length > 0 ? (
          session.recentWorkspaces.map((item) => (
            <div key={item.path} className="settings-row">
              <div className="settings-row-text">
                <span className="settings-row-title">{item.name}</span>
                <span className="settings-row-desc font-mono break-all">{item.path}</span>
              </div>
              <div className="settings-row-control">
                <span className="text-[11px] text-muted-foreground">
                  {formatRelativeTime(item.lastOpenedAt)}
                </span>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  title="从最近列表中移除"
                  onClick={() => void handleForget(item.path)}
                >
                  <XIcon />
                </Button>
              </div>
            </div>
          ))
        ) : (
          <p className="settings-note">还没有最近打开的工作区。</p>
        )}
      </SettingsGroup>

      <SettingsSaveBar
        dirty={dirty}
        saving={saving}
        onSave={() => void handleSave()}
        onReset={() => baseline && setDraft(baseline)}
      />
    </SettingsSection>
  );
}
