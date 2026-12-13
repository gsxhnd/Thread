import { useEffect, useMemo, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Trash2Icon } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { appSettingsGet, appSettingsSet, historyClear } from "@/lib/api";
import type { AppSettings } from "@/lib/api";
import { useAppStore } from "@/stores/app-store";
import { useSettingsStore } from "../settings-store";
import {
  SettingsGroup,
  SettingsRow,
  SettingsSaveBar,
  SettingsSection,
} from "../settings-ui";

const SECTION_ID = "general" as const;

type Draft = {
  defaultTimeoutMs: string;
  followRedirects: boolean;
  verifySsl: boolean;
  inlineBodyKb: string;
  historyLimit: string;
};

function toDraft(settings: AppSettings): Draft {
  return {
    defaultTimeoutMs: String(settings.defaultTimeoutMs),
    followRedirects: settings.followRedirects,
    verifySsl: settings.verifySsl,
    inlineBodyKb: String(Math.round(settings.maxInlineBodyBytes / 1024)),
    historyLimit: String(settings.historyLimit),
  };
}

/** 通用：应用级请求默认值与历史保留（config.toml → app_settings）。 */
export function GeneralSection() {
  const queryClient = useQueryClient();
  const setDirty = useSettingsStore((state) => state.setDirty);
  const hasWorkspace = useAppStore((state) => !!state.snapshot);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [saving, setSaving] = useState(false);
  const [confirmClear, setConfirmClear] = useState(false);
  const [clearing, setClearing] = useState(false);

  const { data: settings } = useQuery({
    queryKey: ["app-settings"],
    queryFn: appSettingsGet,
  });

  useEffect(() => {
    if (settings) setDraft(toDraft(settings));
  }, [settings]);

  const baseline = useMemo(() => (settings ? toDraft(settings) : null), [settings]);
  const dirty = !!draft && !!baseline && JSON.stringify(draft) !== JSON.stringify(baseline);

  useEffect(() => {
    setDirty(SECTION_ID, dirty);
    return () => setDirty(SECTION_ID, false);
  }, [dirty, setDirty]);

  const handleSave = async () => {
    if (!draft || !settings) return;
    setSaving(true);
    try {
      const saved = await appSettingsSet({
        ...settings,
        defaultTimeoutMs: Math.max(1, Math.trunc(Number(draft.defaultTimeoutMs) || 1)),
        followRedirects: draft.followRedirects,
        verifySsl: draft.verifySsl,
        maxInlineBodyBytes: Math.max(0, Math.round((Number(draft.inlineBodyKb) || 0) * 1024)),
        historyLimit: Math.max(0, Math.trunc(Number(draft.historyLimit) || 0)),
      });
      queryClient.setQueryData(["app-settings"], saved);
      setDraft(toDraft(saved));
      toast.success("已保存应用设置（config.toml）");
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    } finally {
      setSaving(false);
    }
  };

  const handleClearHistory = async () => {
    setClearing(true);
    try {
      const result = await historyClear();
      setConfirmClear(false);
      toast.success(`已清空 ${result.deletedCount} 条历史记录`);
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    } finally {
      setClearing(false);
    }
  };

  return (
    <SettingsSection
      title="通用"
      description="应用级默认值写入 config.toml；请求、集合没有单独设置时继承这里。"
    >
      <SettingsGroup title="请求默认值">
        {draft ? (
          <>
            <SettingsRow
              title="默认超时"
              description="单个请求的最大等待时间（毫秒）。请求或集合可单独覆盖。"
              control={
                <Input
                  type="number"
                  min={1}
                  className="settings-number"
                  value={draft.defaultTimeoutMs}
                  onChange={(event) =>
                    setDraft({ ...draft, defaultTimeoutMs: event.target.value })
                  }
                />
              }
            />
            <SettingsRow
              title="跟随重定向"
              description="默认自动跟随 3xx 响应。"
              control={
                <Switch
                  checked={draft.followRedirects}
                  onCheckedChange={(checked) =>
                    setDraft({ ...draft, followRedirects: checked })
                  }
                />
              }
            />
            <SettingsRow
              title="校验 TLS 证书"
              description="关闭后可用于自签名证书调试，但会降低安全性。"
              control={
                <Switch
                  checked={draft.verifySsl}
                  onCheckedChange={(checked) => setDraft({ ...draft, verifySsl: checked })}
                />
              }
            />
            <SettingsRow
              title="响应体内联上限"
              description="超过该大小的响应体会落盘到本地数据目录（单位 KB）。"
              control={
                <Input
                  type="number"
                  min={0}
                  className="settings-number"
                  value={draft.inlineBodyKb}
                  onChange={(event) =>
                    setDraft({ ...draft, inlineBodyKb: event.target.value })
                  }
                />
              }
            />
          </>
        ) : (
          <p className="settings-note">加载中…</p>
        )}
      </SettingsGroup>

      <SettingsGroup title="历史记录">
        {draft ? (
          <SettingsRow
            title="保留条数"
            description="超出后自动清理最旧的记录；0 表示不限制。历史只保存在本地数据目录。"
            control={
              <Input
                type="number"
                min={0}
                className="settings-number"
                value={draft.historyLimit}
                onChange={(event) => setDraft({ ...draft, historyLimit: event.target.value })}
              />
            }
          />
        ) : null}
        <SettingsRow
          title="清空历史"
          description={
            hasWorkspace
              ? "删除当前工作区的全部请求历史，不可恢复。"
              : "需要先打开一个工作区。"
          }
          control={
            confirmClear ? (
              <div className="flex items-center gap-2">
                <Button
                  variant="ghost"
                  size="sm"
                  disabled={clearing}
                  onClick={() => setConfirmClear(false)}
                >
                  取消
                </Button>
                <Button
                  variant="destructive"
                  size="sm"
                  disabled={clearing}
                  onClick={() => void handleClearHistory()}
                >
                  <Trash2Icon /> 确认清空
                </Button>
              </div>
            ) : (
              <Button
                variant="outline"
                size="sm"
                disabled={!hasWorkspace}
                onClick={() => setConfirmClear(true)}
              >
                <Trash2Icon /> 清空…
              </Button>
            )
          }
        />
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
