import type { ReactNode } from "react";
import { Loader2Icon, RotateCcwIcon, SaveIcon } from "lucide-react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

/** 分区外壳：标题 + 说明 + 内容。 */
export function SettingsSection({
  title,
  description,
  children,
}: {
  title: string;
  description?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="settings-section">
      <header className="settings-section-header">
        <h2>{title}</h2>
        {description ? <p>{description}</p> : null}
      </header>
      <div className="flex flex-col gap-4">{children}</div>
    </section>
  );
}

/** 卡片分组：一组相关的设置行。 */
export function SettingsGroup({
  title,
  description,
  actions,
  children,
}: {
  title?: string;
  description?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="settings-group">
      {title || actions ? (
        <div className="settings-group-header">
          <div className="min-w-0">
            {title ? <h3>{title}</h3> : null}
            {description ? <p>{description}</p> : null}
          </div>
          {actions ? <div className="flex shrink-0 items-center gap-2">{actions}</div> : null}
        </div>
      ) : null}
      <div className="settings-group-body">{children}</div>
    </div>
  );
}

/** 单行设置：左侧标题/说明，右侧控件；`stacked` 时控件独占一行。 */
export function SettingsRow({
  title,
  description,
  control,
  stacked = false,
}: {
  title: ReactNode;
  description?: ReactNode;
  control?: ReactNode;
  stacked?: boolean;
}) {
  return (
    <div className={cn("settings-row", stacked && "is-stacked")}>
      <div className="settings-row-text">
        <span className="settings-row-title">{title}</span>
        {description ? <span className="settings-row-desc">{description}</span> : null}
      </div>
      {control ? <div className="settings-row-control">{control}</div> : null}
    </div>
  );
}

/** 分区底部的保存条：仅在有未保存修改时出现。 */
export function SettingsSaveBar({
  dirty,
  saving = false,
  onSave,
  onReset,
  hint,
}: {
  dirty: boolean;
  saving?: boolean;
  onSave: () => void;
  onReset: () => void;
  hint?: string;
}) {
  if (!dirty) return null;

  return (
    <div className="settings-savebar">
      <span className="min-w-0 flex-1 truncate">
        <span className="settings-dirty-dot" aria-hidden />
        {hint ?? "有未保存的修改"}
      </span>
      <Button variant="ghost" size="sm" disabled={saving} onClick={onReset}>
        <RotateCcwIcon /> 还原
      </Button>
      <Button size="sm" disabled={saving} onClick={onSave}>
        {saving ? <Loader2Icon className="animate-spin" /> : <SaveIcon />} 保存
      </Button>
    </div>
  );
}

/** 只读信息行：标签 + 等宽值（路径、指纹等）。 */
export function SettingsInfo({
  label,
  value,
  mono = false,
  action,
}: {
  label: string;
  value: ReactNode;
  mono?: boolean;
  action?: ReactNode;
}) {
  return (
    <div className="settings-info">
      <span className="settings-info-label">{label}</span>
      <span className={cn("settings-info-value", mono && "font-mono")}>{value}</span>
      {action}
    </div>
  );
}
