import { useEffect, useMemo, useRef, type ComponentType } from "react";
import {
  DatabaseIcon,
  FolderIcon,
  InfoIcon,
  PaletteIcon,
  RadioIcon,
  SearchIcon,
  ShieldCheckIcon,
  SlidersHorizontalIcon,
} from "lucide-react";
import { Input } from "@/components/ui/input";
import { onSettingsNavigate } from "@/lib/api";
import { cn } from "@/lib/utils";
import { useSettingsStore, type SettingsSectionId } from "./settings-store";
import { AboutSection } from "./sections/about-section";
import { AppearanceSection } from "./sections/appearance-section";
import { CaptureSection } from "./sections/capture-section";
import { CertificateSection } from "./sections/certificate-section";
import { DataSection } from "./sections/data-section";
import { GeneralSection } from "./sections/general-section";
import { WorkspaceSection } from "./sections/workspace-section";

type SectionDef = {
  id: SettingsSectionId;
  label: string;
  group: string;
  icon: ComponentType<{ className?: string }>;
  /** 搜索用的关键词（空格分隔）。 */
  keywords: string;
  Component: ComponentType;
};

const SECTIONS: SectionDef[] = [
  {
    id: "appearance",
    label: "外观",
    group: "应用",
    icon: PaletteIcon,
    keywords: "主题 深色 浅色 跟随系统 外观 配色 theme dark light",
    Component: AppearanceSection,
  },
  {
    id: "general",
    label: "通用",
    group: "应用",
    icon: SlidersHorizontalIcon,
    keywords: "请求默认值 超时 重定向 证书 内联 历史 保留 清空 timeout ssl",
    Component: GeneralSection,
  },
  {
    id: "data",
    label: "数据与存储",
    group: "应用",
    icon: DatabaseIcon,
    keywords: "路径 配置 数据库 日志 存储 目录 备份 config.toml sqlite",
    Component: DataSection,
  },
  {
    id: "about",
    label: "关于",
    group: "应用",
    icon: InfoIcon,
    keywords: "版本 关于 更新 名称 version",
    Component: AboutSection,
  },
  {
    id: "workspace",
    label: "工作区",
    group: "工作区",
    icon: FolderIcon,
    keywords: "工作区 名称 代理端口 备份 恢复 最近 概览 workspace",
    Component: WorkspaceSection,
  },
  {
    id: "capture",
    label: "抓包",
    group: "工作区",
    icon: RadioIcon,
    keywords: "抓包 代理 持久化 敏感 掩码 解密 条目 body proxy capture",
    Component: CaptureSection,
  },
  {
    id: "certificates",
    label: "证书",
    group: "工作区",
    icon: ShieldCheckIcon,
    keywords: "证书 CA 信任 导出 重新生成 https mitm certificate",
    Component: CertificateSection,
  },
];

const GROUPS = ["应用", "工作区"];

/** 应用与工作区设置：左侧分区导航 + 右侧分区内容。 */
export function SettingsView() {
  const active = useSettingsStore((state) => state.active);
  const setActive = useSettingsStore((state) => state.setActive);
  const query = useSettingsStore((state) => state.query);
  const setQuery = useSettingsStore((state) => state.setQuery);
  const dirty = useSettingsStore((state) => state.dirty);
  const contentRef = useRef<HTMLDivElement>(null);

  // 主窗口通过事件请求跳到某个分区（例如「CA 证书」按钮）。
  useEffect(
    () =>
      onSettingsNavigate((section) => {
        const target = SECTIONS.find((item) => item.id === section);
        if (target) setActive(target.id);
      }),
    [setActive],
  );

  // 切换分区时回到顶部；搜索时保持当前位置。
  useEffect(() => {
    contentRef.current?.scrollTo({ top: 0 });
  }, [active]);

  const needle = query.trim().toLowerCase();
  const visible = useMemo(() => {
    if (!needle) return new Set([active]);
    return new Set(
      SECTIONS.filter((section) =>
        `${section.label} ${section.group} ${section.keywords}`
          .toLowerCase()
          .includes(needle),
      ).map((section) => section.id),
    );
  }, [active, needle]);

  return (
    <div className="settings-layout">
      <nav className="settings-nav" aria-label="设置分区">
        <div className="settings-search">
          <SearchIcon className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={query}
            placeholder="搜索设置"
            className="h-7 pl-7 text-xs"
            onChange={(event) => setQuery(event.target.value)}
          />
        </div>

        <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-2 pb-3">
          {GROUPS.map((group) => (
            <div key={group} className="flex flex-col gap-0.5">
              <span className="settings-nav-group">{group}</span>
              {SECTIONS.filter((section) => section.group === group).map((section) => {
                const Icon = section.icon;
                const isActive = !needle && active === section.id;
                return (
                  <button
                    key={section.id}
                    type="button"
                    data-active={isActive}
                    className={cn("settings-nav-item")}
                    onClick={() => {
                      setQuery("");
                      setActive(section.id);
                    }}
                  >
                    <Icon className="size-3.5" />
                    <span className="min-w-0 flex-1 truncate text-left">{section.label}</span>
                    {dirty[section.id] ? (
                      <span className="settings-dirty-dot" title="有未保存的修改" />
                    ) : null}
                  </button>
                );
              })}
            </div>
          ))}
        </div>
      </nav>

      <div ref={contentRef} className="settings-content">
        {visible.size === 0 ? (
          <div className="settings-empty">
            <SearchIcon className="size-5" />
            <div>
              <p className="text-sm font-medium">没有匹配的设置</p>
              <p className="text-xs text-muted-foreground">换个关键词试试，例如「超时」「证书」「端口」。</p>
            </div>
          </div>
        ) : null}

        {SECTIONS.map((section) => {
          const { Component } = section;
          return (
            <div key={section.id} hidden={!visible.has(section.id)}>
              <Component />
            </div>
          );
        })}
      </div>
    </div>
  );
}
