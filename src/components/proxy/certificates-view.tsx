import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import {
  ArrowLeftIcon,
  DownloadIcon,
  Loader2Icon,
  RefreshCwIcon,
  ShieldCheckIcon,
  TriangleAlertIcon,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  certificateExport,
  certificateInfo,
  certificateRegenerate,
  proxySettingsGet,
  proxySettingsSet,
} from "@/lib/api";
import type { CaptureSettings } from "@/lib/api";
import { useUiStore } from "@/stores/ui-store";

/** 本地 CA 证书：查看、导出、再生成与信任确认。 */
export function CertificatesView() {
  const queryClient = useQueryClient();
  const setView = useUiStore((state) => state.setView);
  const [trusted, setTrusted] = useState<boolean | null>(null);
  const [pending, setPending] = useState(false);

  const { data: info, refetch, isFetching } = useQuery({
    queryKey: ["certificate-info"],
    queryFn: certificateInfo,
  });
  const { data: settings } = useQuery({
    queryKey: ["proxy-settings"],
    queryFn: proxySettingsGet,
  });

  useEffect(() => {
    if (settings) setTrusted(settings.caTrustAcknowledged);
  }, [settings]);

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
    if (
      !window.confirm(
        "重新生成 CA 后，之前信任旧证书的客户端必须重新信任新证书。继续？",
      )
    ) {
      return;
    }
    setPending(true);
    try {
      await certificateRegenerate();
      await queryClient.invalidateQueries({ queryKey: ["certificate-info"] });
      toast.success("已生成新的本地 CA");
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    } finally {
      setPending(false);
    }
  };

  const handleTrust = async (next: boolean) => {
    if (!settings) return;
    const update: CaptureSettings = { ...settings, caTrustAcknowledged: next };
    try {
      const saved = await proxySettingsSet(update);
      setTrusted(saved.caTrustAcknowledged);
      await queryClient.invalidateQueries({ queryKey: ["proxy-settings"] });
      toast.success(next ? "已标记为信任 Thread CA" : "已取消信任标记");
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    }
  };

  return (
    <div className="min-h-0 flex-1 overflow-y-auto px-6 py-5">
      <header className="mb-5 flex items-start gap-3">
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <div className="flex items-center gap-2">
            <ShieldCheckIcon className="size-4 text-muted-foreground" />
            <h2 className="text-sm font-medium">CA 证书</h2>
          </div>
          <p className="max-w-2xl text-xs leading-relaxed text-muted-foreground">
            Thread 生成本地根证书用于解密 HTTPS 抓包。证书不会自动安装；导出后请在系统或浏览器中手动信任，并在完成后删除。
          </p>
        </div>
        <div className="flex gap-2">
          <Button variant="ghost" size="sm" onClick={() => setView("proxy")}>
            <ArrowLeftIcon /> 返回代理
          </Button>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              void refetch();
            }}
          >
            <RefreshCwIcon className={isFetching ? "animate-spin" : undefined} /> 刷新
          </Button>
        </div>
      </header>

      <div className="grid max-w-4xl gap-4 lg:grid-cols-[minmax(0,1.2fr)_minmax(0,0.8fr)]">
        <section className="flex flex-col gap-3 rounded-xl border border-border bg-card p-4">
          <h3 className="text-sm font-medium">公开信息</h3>
          {info ? (
            <>
              <Info label="Common Name" value={info.commonName} mono />
              <Info label="SHA-256 指纹" value={info.fingerprintSha256} mono breakAll />
              <Info
                label="创建时间"
                value={new Date(info.createdAt).toLocaleString()}
              />
              <Info label="证书文件" value={info.certPath} mono breakAll />
              <div className="flex flex-wrap gap-2 pt-1">
                <Button size="sm" onClick={() => void handleExport()}>
                  <DownloadIcon /> 导出证书（PEM）
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  disabled={pending}
                  onClick={() => void handleRegenerate()}
                >
                  {pending ? <Loader2Icon className="animate-spin" /> : <RefreshCwIcon />}
                  重新生成 CA
                </Button>
              </div>
              <p className="text-[11px] leading-relaxed text-muted-foreground">
                私钥保存在本地数据目录，不会导出。重新生成 CA 不会卸载旧证书；旧证书需要手动从系统信任库删除。
              </p>
            </>
          ) : (
            <p className="text-xs text-muted-foreground">正在读取证书…</p>
          )}
        </section>

        <div className="flex flex-col gap-4">
          <section className="flex flex-col gap-3 rounded-xl border border-border bg-card p-4">
            <h3 className="text-sm font-medium">信任确认</h3>
            <label className="flex items-start gap-2 text-xs">
              <input
                type="checkbox"
                className="mt-0.5 size-3.5 accent-primary"
                checked={trusted ?? false}
                disabled={trusted === null}
                onChange={(event) => void handleTrust(event.target.checked)}
              />
              <span>
                我已在操作系统或浏览器中信任 Thread CA。只有勾选并启用 HTTPS 解密后，代理才会解密 TLS 流量。
              </span>
            </label>
            {trusted ? (
              <p className="text-[11px] text-status-success">
                已记录信任标记；CA 是否真的被系统信任仍需在客户端验证。
              </p>
            ) : (
              <p className="flex items-start gap-1.5 text-[11px] text-notice-foreground">
                <TriangleAlertIcon className="mt-0.5 size-3.5 shrink-0" />
                未确认信任时，HTTPS CONNECT 只会原样转发，不解密。
              </p>
            )}
          </section>

          <section className="flex flex-col gap-2 rounded-xl border border-border bg-card p-4 text-xs leading-relaxed text-muted-foreground">
            <h3 className="text-sm font-medium text-foreground">手动信任与移除</h3>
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
          </section>
        </div>
      </div>
    </div>
  );
}

function Info({
  label,
  value,
  mono = false,
  breakAll = false,
}: {
  label: string;
  value: string;
  mono?: boolean;
  breakAll?: boolean;
}) {
  return (
    <div className="flex flex-col gap-0.5">
      <span className="text-[11px] text-muted-foreground">{label}</span>
      <span
        className={`text-xs ${mono ? "font-mono" : ""} ${breakAll ? "break-all" : "break-words"}`}
      >
        {value}
      </span>
    </div>
  );
}
