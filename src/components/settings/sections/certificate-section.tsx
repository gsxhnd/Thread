import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import {
  DownloadIcon,
  Loader2Icon,
  RefreshCwIcon,
  ShieldCheckIcon,
  TriangleAlertIcon,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import {
  certificateExport,
  certificateInfo,
  certificateRegenerate,
  proxySettingsGet,
  proxySettingsSet,
} from "@/lib/api";
import {
  SettingsGroup,
  SettingsInfo,
  SettingsRow,
  SettingsSection,
} from "../settings-ui";

/** 证书：本地 CA 的查看、导出、再生成与信任确认。 */
export function CertificateSection() {
  const queryClient = useQueryClient();
  const [pending, setPending] = useState(false);
  const [confirmRegenerate, setConfirmRegenerate] = useState(false);
  const [savingTrust, setSavingTrust] = useState(false);

  const { data: info, isFetching } = useQuery({
    queryKey: ["certificate-info"],
    queryFn: certificateInfo,
  });
  const { data: settings } = useQuery({
    queryKey: ["proxy-settings"],
    queryFn: proxySettingsGet,
  });

  const trusted = settings?.caTrustAcknowledged ?? false;

  const handleExport = async () => {
    const path = await saveDialog({
      title: "导出 Thread CA 证书",
      defaultPath: "thread-ca.pem",
      filters: [{ name: "PEM certificate", extensions: ["pem", "crt"] }],
    });
    if (!path) return;
    try {
      const exported = await certificateExport(path);
      toast.success(`证书已导出：${exported}`);
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    }
  };

  const handleRegenerate = async () => {
    setPending(true);
    try {
      await certificateRegenerate();
      await queryClient.invalidateQueries({ queryKey: ["certificate-info"] });
      setConfirmRegenerate(false);
      toast.success("已生成新的本地 CA");
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    } finally {
      setPending(false);
    }
  };

  const handleTrust = async (next: boolean) => {
    setSavingTrust(true);
    try {
      const current = await proxySettingsGet();
      const saved = await proxySettingsSet({ ...current, caTrustAcknowledged: next });
      queryClient.setQueryData(["proxy-settings"], saved);
      toast.success(next ? "已标记为信任 Thread CA" : "已取消信任标记");
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    } finally {
      setSavingTrust(false);
    }
  };

  return (
    <SettingsSection
      title="证书"
      description="Thread 生成本地根证书用于解密 HTTPS 抓包。证书不会自动安装；导出后请在系统或浏览器中手动信任。"
    >
      <SettingsGroup title="本地 CA">
        {info ? (
          <>
            <SettingsInfo label="Common Name" value={info.commonName} mono />
            <SettingsInfo label="SHA-256 指纹" value={info.fingerprintSha256} mono />
            <SettingsInfo label="创建时间" value={new Date(info.createdAt).toLocaleString()} />
            <SettingsInfo label="证书文件" value={info.certPath} mono />
            <SettingsRow
              title="导出证书"
              description="导出 PEM 文件，用于在系统或浏览器中手动信任。私钥保存在本地数据目录，不会导出。"
              control={
                <div className="flex items-center gap-2">
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={isFetching}
                    onClick={() => void queryClient.invalidateQueries({ queryKey: ["certificate-info"] })}
                  >
                    <RefreshCwIcon className={isFetching ? "animate-spin" : undefined} /> 刷新
                  </Button>
                  <Button variant="outline" size="sm" onClick={() => void handleExport()}>
                    <DownloadIcon /> 导出 PEM
                  </Button>
                </div>
              }
            />
            <SettingsRow
              title="重新生成 CA"
              description="重新生成后，之前信任旧证书的客户端必须重新信任新证书；旧证书需要手动从系统信任库删除。"
              control={
                confirmRegenerate ? (
                  <div className="flex items-center gap-2">
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={pending}
                      onClick={() => setConfirmRegenerate(false)}
                    >
                      取消
                    </Button>
                    <Button
                      variant="destructive"
                      size="sm"
                      disabled={pending}
                      onClick={() => void handleRegenerate()}
                    >
                      {pending ? <Loader2Icon className="animate-spin" /> : <RefreshCwIcon />}
                      确认重新生成
                    </Button>
                  </div>
                ) : (
                  <Button variant="outline" size="sm" onClick={() => setConfirmRegenerate(true)}>
                    <RefreshCwIcon /> 重新生成…
                  </Button>
                )
              }
            />
          </>
        ) : (
          <p className="settings-note">正在读取证书…</p>
        )}
      </SettingsGroup>

      <SettingsGroup title="信任确认">
        <SettingsRow
          title="我已信任 Thread CA"
          description="只有勾选并在「抓包」中启用 HTTPS 解密后，代理才会解密 TLS 流量。这只是记录，CA 是否真的被系统信任仍需在客户端验证。"
          control={
            <Switch
              checked={trusted}
              disabled={!settings || savingTrust}
              onCheckedChange={(checked) => void handleTrust(checked)}
            />
          }
        />
        {trusted ? (
          <p className="settings-note flex items-start gap-1.5 text-status-success">
            <ShieldCheckIcon className="mt-0.5 size-3.5 shrink-0" />
            已记录信任标记。
          </p>
        ) : (
          <p className="settings-note flex items-start gap-1.5 text-notice-foreground">
            <TriangleAlertIcon className="mt-0.5 size-3.5 shrink-0" />
            未确认信任时，HTTPS CONNECT 只会原样转发，不解密。
          </p>
        )}
      </SettingsGroup>

      <SettingsGroup title="手动信任与移除">
        <div className="settings-prose">
          <p>
            <span className="font-medium text-foreground">macOS：</span>
            双击导出的 PEM 加入 Keychain → 在「钥匙串访问」中找到 Thread Local CA → 设为始终信任。移除时直接删除该证书。
          </p>
          <p>
            <span className="font-medium text-foreground">Windows：</span>
            运行 <span className="font-mono">certmgr.msc</span>，导入到「受信任的根证书颁发机构」，移除时在同一位置删除。
          </p>
          <p>
            <span className="font-medium text-foreground">Linux：</span>
            将 PEM 放到系统 CA 目录并执行 <span className="font-mono">update-ca-certificates</span>；浏览器有自己的信任库时需单独导入。
          </p>
        </div>
      </SettingsGroup>
    </SettingsSection>
  );
}
