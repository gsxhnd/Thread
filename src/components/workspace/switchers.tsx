import { useEffect, useState } from "react";
import { Select as SelectPrimitive } from "@base-ui/react/select";
import { ChevronsUpDownIcon, FolderIcon, LayersIcon } from "lucide-react";
import { toast } from "sonner";
import { Select, SelectContent, SelectItem } from "@/components/ui/select";
import { environmentActivate, sessionGet } from "@/lib/api";
import type { RecentWorkspace } from "@/lib/api";
import { cn } from "@/lib/utils";
import { activeEnvironmentPath, useAppStore } from "@/stores/app-store";
import { useTabsStore } from "@/stores/tabs-store";
import { useUiStore } from "@/stores/ui-store";

type SwitcherOption = { value: string; label: string };

type GhostSwitcherProps = {
  value: string;
  onValueChange: (value: string) => void;
  options: readonly SwitcherOption[];
  icon: typeof FolderIcon;
  label: string;
  title: string;
  className?: string;
};

/**
 * 标题栏里的切换器：无边框、无底色，只在悬停/展开时浮出一层灰底。
 *
 * 标题栏本身是拖拽区，视觉上应该尽量「空」，所以不用带边框的表单下拉。
 */
function GhostSwitcher({
  value,
  onValueChange,
  options,
  icon: Icon,
  label,
  title,
  className,
}: GhostSwitcherProps) {
  const selected = options.find((option) => option.value === value);

  return (
    <Select value={value} onValueChange={(next) => onValueChange(String(next))}>
      <SelectPrimitive.Trigger
        title={title}
        aria-label={label}
        data-slot="trigger"
        className={cn(
          "ghost-switcher group flex max-w-56 min-w-0 items-center gap-1.5 text-[13px] text-muted-foreground outline-none transition-colors select-none",
          className,
        )}
      >
        <Icon className="size-3.5 shrink-0 opacity-70" />
        <span className="truncate">{selected?.label ?? "—"}</span>
        <ChevronsUpDownIcon className="size-3 shrink-0 opacity-40 transition-opacity group-hover:opacity-70" />
      </SelectPrimitive.Trigger>
      <SelectContent align="start" className="min-w-44">
        {options.map((option) => (
          <SelectItem key={option.value} value={option.value}>
            {option.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

/**
 * 工作区切换（标题栏左侧）。
 *
 * 列出当前工作区与最近打开过的工作区；切换后关闭所有标签页并回到请求视图，
 * 避免旧工作区的请求路径残留。
 */
export function WorkspaceSwitcher({ className }: { className?: string }) {
  const snapshot = useAppStore((state) => state.snapshot);
  const openWorkspace = useAppStore((state) => state.openWorkspace);
  const [recent, setRecent] = useState<RecentWorkspace[]>([]);

  const root = snapshot?.index.root;

  useEffect(() => {
    if (!root) return;
    let cancelled = false;
    void sessionGet()
      .then((session) => {
        if (!cancelled) setRecent(session.recentWorkspaces);
      })
      .catch(() => {
        if (!cancelled) setRecent([]);
      });
    return () => {
      cancelled = true;
    };
  }, [root]);

  if (!snapshot || !root) return null;

  const options = [
    { path: root, name: snapshot.index.name },
    ...recent.filter((item) => item.path !== root),
  ];

  const handleChange = async (path: string) => {
    if (!path || path === root) return;
    const item = recent.find((entry) => entry.path === path);
    try {
      await openWorkspace(path, item?.name, "open");
      useTabsStore.getState().closeAll();
      useUiStore.getState().setView("request");
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    }
  };

  return (
    <GhostSwitcher
      label="工作区"
      title={`切换工作区（当前：${root}）`}
      icon={FolderIcon}
      className={className}
      value={root}
      onValueChange={(path) => void handleChange(path)}
      options={options.map((item) => ({ value: item.path, label: item.name }))}
    />
  );
}

/** 环境切换（标题栏右侧）：激活结果写入工作区配置。 */
export function EnvironmentSwitcher({ className }: { className?: string }) {
  const snapshot = useAppStore((state) => state.snapshot);
  const setSnapshot = useAppStore((state) => state.setSnapshot);

  if (!snapshot) return null;

  const environmentPath = activeEnvironmentPath(snapshot);
  const environments = snapshot.index.environments;

  const handleChange = async (path: string) => {
    try {
      const next = await environmentActivate(path);
      setSnapshot(next);
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    }
  };

  return (
    <GhostSwitcher
      label="环境"
      title="切换环境（变量来自 environments/*.env.json）"
      icon={LayersIcon}
      className={className}
      value={environmentPath ?? ""}
      onValueChange={(path) => void handleChange(path)}
      options={[
        { value: "", label: "未激活环境" },
        ...environments.map((environment) => ({
          value: environment.path,
          label: environment.name,
        })),
      ]}
    />
  );
}
