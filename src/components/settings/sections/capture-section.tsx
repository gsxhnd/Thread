import { useEffect, useMemo, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowRightIcon } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { proxySettingsGet, proxySettingsSet, proxyStatus } from "@/lib/api";
import type { CaptureSettings } from "@/lib/api";
import { useSettingsStore } from "../settings-store";
import {
  SettingsGroup,
  SettingsRow,
  SettingsSaveBar,
  SettingsSection,
} from "../settings-ui";

const SECTION_ID = "capture" as const;

type Draft = {
  persistSessions: boolean;
  maskSensitive: boolean;
  decryptHttps: boolean;
  maxEntries: string;
  maxBodyKb: string;
};

function toDraft(settings: CaptureSettings): Draft {
  return {
    persistSessions: settings.persistSessions,
    maskSensitive: settings.maskSensitive,
    decryptHttps: settings.decryptHttps,
    maxEntries: String(settings.maxEntries),
    maxBodyKb: String(Math.round(settings.maxBodyBytes / 1024)),
  };
}

/** 抓包：捕获行为偏好（config.toml → proxy_settings）。 */
export function CaptureSection() {
  const queryClient = useQueryClient();
  const setDirty = useSettingsStore((state) => state.setDirty);
  const setActive = useSettingsStore((state) => state.setActive);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [saving, setSaving] = useState(false);

  const { data: settings } = useQuery({
    queryKey: ["proxy-settings"],
    queryFn: proxySettingsGet,
  });
  const { data: status } = useQuery({
    queryKey: ["proxy-status"],
    queryFn: proxyStatus,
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
    if (!draft) return;
    setSaving(true);
    try {
      // 证书信任标记由「证书」分区维护，这里只合并本分区负责的字段。
      const current = await proxySettingsGet();
      const saved = await proxySettingsSet({
        ...current,
        persistSessions: draft.persistSessions,
        maskSensitive: draft.maskSensitive,
        decryptHttps: draft.decryptHttps,
        maxEntries: Math.min(50_000, Math.max(50, Math.trunc(Number(draft.maxEntries) || 50))),
        maxBodyBytes: Math.max(0, Math.round((Number(draft.maxBodyKb) || 0) * 1024)),
      });
      queryClient.setQueryData(["proxy-settings"], saved);
      setDraft(toDraft(saved));
      toast.success("抓包设置已保存（config.toml）");
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    } finally {
      setSaving(false);
    }
  };

  const trusted = settings?.caTrustAcknowledged ?? false;

  return (
    <SettingsSection
      title="抓包"
      description="代理只在本机监听，客户端显式指向该端口时才会经过；应用不会修改系统代理设置。"
    >
      <SettingsGroup title="状态">
        <SettingsRow
          title="当前代理"
          description="启停与流量列表在主窗口的「抓包」视图里操作。"
          control={
            <span className="settings-status">
              <span
                className={`size-1.5 rounded-full ${
                  status?.running
                    ? status.paused
                      ? "bg-notice"
                      : "bg-status-success"
                    : "bg-muted-foreground"
                }`}
              />
              {status?.running
                ? `127.0.0.1:${status.port ?? "?"}${status.paused ? " · 已暂停记录" : ""}`
                : "未启动"}
            </span>
          }
        />
      </SettingsGroup>

      <SettingsGroup title="记录">
        {draft ? (
          <>
            <SettingsRow
              title="持久化会话"
              description="把会话与条目写入本地 SQLite；关闭时流量只保留在内存中。"
              control={
                <Switch
                  checked={draft.persistSessions}
                  onCheckedChange={(checked) =>
                    setDraft({ ...draft, persistSessions: checked })
                  }
                />
              }
            />
            <SettingsRow
              title="隐藏敏感字段"
              description="对 Authorization、Cookie 等请求头与敏感查询参数的值做掩码。"
              control={
                <Switch
                  checked={draft.maskSensitive}
                  onCheckedChange={(checked) => setDraft({ ...draft, maskSensitive: checked })}
                />
              }
            />
            <SettingsRow
              title="每个会话最大条目数"
              description="超出后丢弃最旧的条目（50 – 50000）。"
              control={
                <Input
                  type="number"
                  min={50}
                  max={50000}
                  className="settings-number"
                  value={draft.maxEntries}
                  onChange={(event) => setDraft({ ...draft, maxEntries: event.target.value })}
                />
              }
            />
            <SettingsRow
              title="单个 Body 上限"
              description="超过该大小的请求/响应体只计数不保存（单位 KB，0 表示不保存 Body）。"
              control={
                <Input
                  type="number"
                  min={0}
                  className="settings-number"
                  value={draft.maxBodyKb}
                  onChange={(event) => setDraft({ ...draft, maxBodyKb: event.target.value })}
                />
              }
            />
          </>
        ) : (
          <p className="settings-note">加载中…</p>
        )}
      </SettingsGroup>

      <SettingsGroup title="HTTPS 解密">
        {draft ? (
          <SettingsRow
            title="解密 HTTPS"
            description="对 CONNECT 目标做 MITM 解密；需要先在系统中信任 Thread CA。"
            control={
              <Switch
                checked={draft.decryptHttps}
                onCheckedChange={(checked) => setDraft({ ...draft, decryptHttps: checked })}
              />
            }
          />
        ) : null}
        {draft?.decryptHttps && !trusted ? (
          <div className="settings-callout">
            <span>
              尚未确认信任 Thread CA，HTTPS CONNECT 只会原样转发、不解密。
            </span>
            <Button variant="ghost" size="sm" onClick={() => setActive("certificates")}>
              前往证书设置 <ArrowRightIcon />
            </Button>
          </div>
        ) : null}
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
