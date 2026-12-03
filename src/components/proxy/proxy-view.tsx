import { useEffect, useMemo, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  PauseIcon,
  PlayIcon,
  RadioIcon,
  RefreshCwIcon,
  SearchIcon,
  ShieldCheckIcon,
  SquareIcon,
  Trash2Icon,
  XIcon,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { SelectField } from "@/components/ui/select-field";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  onProxyEntry,
  onProxyStatus,
  proxyClear,
  proxyDeleteSession,
  proxyEntries,
  proxyEntry,
  proxyPause,
  proxySessions,
  proxySettingsGet,
  proxySettingsSet,
  proxyStart,
  proxyStatus,
  proxyStop,
  workspaceUpdateSettings,
} from "@/lib/api";
import type {
  CaptureSettings,
  ProxyEntrySummary,
  ProxyEntryDetail,
} from "@/lib/api";
import { methodColor, statusSurface, formatBytes, formatDuration } from "@/lib/format";
import { useAppStore } from "@/stores/app-store";
import { useUiStore } from "@/stores/ui-store";

/** 抓包代理：启停、抓包设置、流量列表与详情。 */
export function ProxyView() {
  const queryClient = useQueryClient();
  const snapshot = useAppStore((state) => state.snapshot);
  const setSnapshot = useAppStore((state) => state.setSnapshot);
  const setView = useUiStore((state) => state.setView);

  const [selectedSession, setSelectedSession] = useState<string | null>(null);
  const [selectedEntryId, setSelectedEntryId] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [methodFilter, setMethodFilter] = useState("");
  const [portDraft, setPortDraft] = useState(snapshot?.config.proxy.port ?? 9090);
  const [settingsDraft, setSettingsDraft] = useState<CaptureSettings | null>(null);
  const [maxBodyKb, setMaxBodyKb] = useState("1024");

  const { data: status } = useQuery({ queryKey: ["proxy-status"], queryFn: proxyStatus });
  const { data: settings } = useQuery({
    queryKey: ["proxy-settings"],
    queryFn: proxySettingsGet,
  });
  const { data: sessions = [] } = useQuery({
    queryKey: ["proxy-sessions"],
    queryFn: proxySessions,
  });
  const { data: entries = [] } = useQuery({
    queryKey: ["proxy-entries", selectedSession],
    queryFn: () => proxyEntries(selectedSession),
  });
  const { data: detail } = useQuery({
    queryKey: ["proxy-entry", selectedEntryId],
    queryFn: () => proxyEntry(selectedEntryId as string),
    enabled: !!selectedEntryId,
  });

  useEffect(() => {
    if (settings) {
      setSettingsDraft(settings);
      setMaxBodyKb(String(Math.max(0, Math.round(settings.maxBodyBytes / 1024))));
    }
  }, [settings]);

  useEffect(() => {
    setPortDraft(snapshot?.config.proxy.port ?? 9090);
  }, [snapshot?.config.proxy.port]);

  // Live traffic and status from the Rust proxy event bridge.
  useEffect(() => {
    const stopEntry = onProxyEntry((entry) => {
      queryClient.setQueryData<ProxyEntrySummary[]>(
        ["proxy-entries", null],
        (current) => {
          if (!current) return [entry];
          return [entry, ...current].slice(0, 2_000);
        },
      );
      queryClient.setQueryData<ProxyEntrySummary[]>(
        ["proxy-entries", entry.sessionId],
        (current) => {
          if (!current) return [entry];
          return [entry, ...current].slice(0, 2_000);
        },
      );
    });
    const stopStatus = onProxyStatus((next) => {
      queryClient.setQueryData(["proxy-status"], next);
      void queryClient.invalidateQueries({ queryKey: ["proxy-sessions"] });
    });
    return () => {
      stopEntry();
      stopStatus();
    };
  }, [queryClient]);

  const filtersActive = search.trim().length > 0 || methodFilter.length > 0;
  const filtered = useMemo(() => {
    const needle = search.trim().toLowerCase();
    return entries.filter((entry) => {
      if (methodFilter && entry.method !== methodFilter) return false;
      if (!needle) return true;
      return [entry.method, entry.url, entry.host, entry.path, entry.statusCode, entry.mode]
        .join(" ")
        .toLowerCase()
        .includes(needle);
    });
  }, [entries, methodFilter, search]);

  const canClear = !!(selectedSession || status?.sessionId);
  const invalidateTraffic = () => {
    void queryClient.invalidateQueries({ queryKey: ["proxy-entry"] });
    void queryClient.invalidateQueries({ queryKey: ["proxy-entries"] });
  };

  const handleStart = async () => {
    try {
      const started = await proxyStart({ port: portDraft });
      queryClient.setQueryData(["proxy-status"], started);
      setSelectedSession(started.sessionId ?? null);
      setSelectedEntryId(null);
      invalidateTraffic();
      toast.success(`代理已启动：127.0.0.1:${started.port ?? portDraft}`);
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    }
  };

  const handleStop = async () => {
    const stopped = await proxyStop();
    queryClient.setQueryData(["proxy-status"], stopped);
    toast.success("代理已停止");
  };

  const handlePause = async () => {
    if (!status) return;
    const next = await proxyPause(!status.paused);
    queryClient.setQueryData(["proxy-status"], next);
  };

  const handleClear = async () => {
    try {
      await proxyClear(selectedSession ?? status?.sessionId ?? null);
      invalidateTraffic();
      setSelectedEntryId(null);
      toast.success("已清空当前会话流量");
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    }
  };

  const handleDeleteSession = async () => {
    if (!selectedSession) return;
    try {
      await proxyDeleteSession(selectedSession);
      setSelectedSession(null);
      setSelectedEntryId(null);
      await queryClient.invalidateQueries({ queryKey: ["proxy-sessions"] });
      invalidateTraffic();
      toast.success("已删除会话");
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    }
  };

  const handleSavePort = async () => {
    if (!snapshot) return;
    const next = await workspaceUpdateSettings({
      proxy: {
        port: Math.min(65535, Math.max(0, portDraft)),
        autoStart: snapshot.config.proxy.autoStart,
      },
    });
    setSnapshot(next);
    toast.success("代理端口已写入工作区配置");
  };

  const handleSaveSettings = async () => {
    if (!settingsDraft) return;
    const saved = await proxySettingsSet({
      ...settingsDraft,
      maxBodyBytes: Math.max(0, Number(maxBodyKb) || 0) * 1024,
    });
    setSettingsDraft(saved);
    await queryClient.invalidateQueries({ queryKey: ["proxy-settings"] });
    toast.success("抓包设置已保存（config.toml）");
  };

  const sessionOptions = [
    ...(status?.sessionId ? [{ value: status.sessionId, label: "当前会话（实时）" }] : []),
    ...sessions
      .filter((item) => item.id !== status?.sessionId)
      .map((item) => ({
        value: item.id,
        label: `${formatTime(item.startedAt)} · ${item.port} · ${item.entryCount} 条`,
      })),
    ...(selectedSession === null
      ? [{ value: "", label: status?.sessionId ? "当前会话（实时）" : "最近会话" }]
      : []),
  ];

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <header className="flex shrink-0 flex-wrap items-center gap-3 border-b border-border px-4 py-3">
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <div className="flex items-center gap-2">
            <RadioIcon className="size-4 text-muted-foreground" />
            <h2 className="text-sm font-medium">抓包代理</h2>
            <span
              className={`size-1.5 rounded-full ${
                status?.running
                  ? status.paused
                    ? "bg-notice"
                    : "bg-status-success"
                  : "bg-muted-foreground"
              }`}
            />
            <span className="text-xs text-muted-foreground">
              {status?.running
                ? `127.0.0.1:${status.port ?? "?"}${status.paused ? " · 已暂停记录" : ""}`
                : "未启动"}
            </span>
          </div>
          <p className="text-xs text-muted-foreground">
            仅本机客户端显式配置此端口时才会经过代理；应用不会修改系统代理设置。
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              void queryClient.invalidateQueries();
            }}
          >
            <RefreshCwIcon /> 刷新
          </Button>
          <Button variant="outline" size="sm" onClick={() => setView("certificates")}>
            <ShieldCheckIcon /> CA 证书
          </Button>
          {status?.running ? (
            <>
              <Button variant="outline" size="sm" onClick={() => void handlePause()}>
                {status.paused ? <PlayIcon /> : <PauseIcon />}
                {status.paused ? "继续记录" : "暂停记录"}
              </Button>
              <Button variant="destructive" size="sm" onClick={() => void handleStop()}>
                <SquareIcon /> 停止
              </Button>
            </>
          ) : (
            <Button size="sm" onClick={() => void handleStart()}>
              <PlayIcon /> 启动
            </Button>
          )}
        </div>
      </header>

      <div className="flex min-h-0 flex-1">
        <aside className="flex w-72 shrink-0 flex-col gap-4 overflow-y-auto border-r border-border bg-shell-secondary p-3">
          <section className="flex flex-col gap-2">
            <h3 className="text-xs font-medium">监听端口</h3>
            <div className="flex items-center gap-2">
              <Input
                type="number"
                min={0}
                max={65535}
                className="font-mono text-xs"
                value={portDraft}
                onChange={(event) => setPortDraft(Number(event.target.value) || 0)}
              />
              <Button variant="outline" size="sm" onClick={() => void handleSavePort()}>
                保存
              </Button>
            </div>
            <p className="text-[11px] text-muted-foreground">
              0 表示运行时随机选择空闲端口。端口写入工作区配置。
            </p>
          </section>

          <section className="flex flex-col gap-2 border-t border-border pt-3">
            <h3 className="text-xs font-medium">会话</h3>
            <SelectField
              value={selectedSession ?? (status?.sessionId ? status.sessionId : "")}
              onValueChange={(value) => {
                setSelectedSession(value || null);
                setSelectedEntryId(null);
              }}
              options={sessionOptions}
            />
            <div className="flex gap-2">
              <Button
                variant="outline"
                size="sm"
                disabled={!canClear}
                onClick={() => void handleClear()}
              >
                <Trash2Icon /> 清空流量
              </Button>
              <Button
                variant="outline"
                size="sm"
                disabled={!selectedSession || selectedSession === status?.sessionId}
                onClick={() => void handleDeleteSession()}
              >
                删除会话
              </Button>
            </div>
          </section>

          <section className="flex flex-col gap-3 border-t border-border pt-3">
            <h3 className="text-xs font-medium">抓包设置</h3>
            {settingsDraft ? (
              <>
                <label className="flex items-center gap-2 text-xs">
                  <input
                    type="checkbox"
                    className="size-3.5 accent-primary"
                    checked={settingsDraft.persistSessions}
                    onChange={(event) =>
                      setSettingsDraft({
                        ...settingsDraft,
                        persistSessions: event.target.checked,
                      })
                    }
                  />
                  写入 SQLite 持久化会话
                </label>
                <label className="flex items-center gap-2 text-xs">
                  <input
                    type="checkbox"
                    className="size-3.5 accent-primary"
                    checked={settingsDraft.maskSensitive}
                    onChange={(event) =>
                      setSettingsDraft({
                        ...settingsDraft,
                        maskSensitive: event.target.checked,
                      })
                    }
                  />
                  隐藏敏感 Headers 与参数
                </label>
                <label className="flex items-center gap-2 text-xs">
                  <input
                    type="checkbox"
                    className="size-3.5 accent-primary"
                    checked={settingsDraft.decryptHttps}
                    onChange={(event) =>
                      setSettingsDraft({
                        ...settingsDraft,
                        decryptHttps: event.target.checked,
                      })
                    }
                  />
                  解密 HTTPS（需要信任 CA）
                </label>
                <label className="flex items-center gap-2 text-xs">
                  <input
                    type="checkbox"
                    className="size-3.5 accent-primary"
                    checked={settingsDraft.caTrustAcknowledged}
                    onChange={(event) =>
                      setSettingsDraft({
                        ...settingsDraft,
                        caTrustAcknowledged: event.target.checked,
                      })
                    }
                  />
                  我已信任 Thread CA
                </label>
                <label className="flex flex-col gap-1 text-[11px] text-muted-foreground">
                  每个会话最大条目数
                  <Input
                    type="number"
                    min={50}
                    max={50000}
                    className="font-mono text-xs"
                    value={settingsDraft.maxEntries}
                    onChange={(event) =>
                      setSettingsDraft({
                        ...settingsDraft,
                        maxEntries: Number(event.target.value) || 50,
                      })
                    }
                  />
                </label>
                <label className="flex flex-col gap-1 text-[11px] text-muted-foreground">
                  单个 Body 上限（KB）
                  <Input
                    type="number"
                    min={0}
                    className="font-mono text-xs"
                    value={maxBodyKb}
                    onChange={(event) => setMaxBodyKb(event.target.value)}
                  />
                </label>
                <Button size="sm" onClick={() => void handleSaveSettings()}>
                  保存抓包设置
                </Button>
              </>
            ) : (
              <p className="text-xs text-muted-foreground">加载中…</p>
            )}
          </section>
        </aside>

        <div className="flex min-w-0 flex-1 flex-col">
          <div className="flex shrink-0 flex-wrap items-center gap-2 border-b border-border px-3 py-2">
            <div className="relative min-w-0 flex-1">
              <SearchIcon className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground" />
              <Input
                className="pl-8"
                value={search}
                placeholder="搜索域名、路径、状态码…"
                onChange={(event) => setSearch(event.target.value)}
              />
            </div>
            <SelectField
              className="w-32 shrink-0"
              value={methodFilter}
              onValueChange={setMethodFilter}
              options={[
                { value: "", label: "全部方法" },
                ...["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"].map(
                  (method) => ({ value: method, label: method }),
                ),
              ]}
            />
            <span className="text-xs text-muted-foreground">
              {filtered.length}
              {filtersActive ? ` / ${entries.length}` : ""} 条
            </span>
          </div>

          <div className="min-h-0 flex-1 overflow-y-auto">
            <ProxyTrafficTable
              entries={filtered}
              selectedId={selectedEntryId}
              onSelect={setSelectedEntryId}
            />
          </div>

          {selectedEntryId ? (
            <div className="flex min-h-0 basis-1/2 flex-col border-t border-border">
              <div className="flex shrink-0 items-center gap-2 border-b border-border px-3 py-1.5">
                <span className="text-xs font-medium">条目详情</span>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  className="ml-auto"
                  onClick={() => setSelectedEntryId(null)}
                >
                  <XIcon />
                </Button>
              </div>
              <div className="min-h-0 flex-1 overflow-y-auto p-3">
                {detail ? (
                  <ProxyEntryView detail={detail} />
                ) : (
                  <p className="text-xs text-muted-foreground">加载中…</p>
                )}
              </div>
            </div>
          ) : null}
        </div>
      </div>
    </div>
  );
}

function ProxyTrafficTable({
  entries,
  selectedId,
  onSelect,
}: {
  entries: ProxyEntrySummary[];
  selectedId: string | null;
  onSelect: (id: string) => void;
}) {
  if (entries.length === 0) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-2 p-8 text-center">
        <RadioIcon className="size-5 text-muted-foreground" />
        <span className="text-sm font-medium">还没有流量</span>
        <p className="max-w-sm text-xs leading-relaxed text-muted-foreground">
          启动代理并让客户端指向它。HTTP 会直接记录；HTTPS 在启用解密且信任 CA 后才会显示明文。
        </p>
      </div>
    );
  }
  return (
    <table className="w-full text-xs">
      <thead className="sticky top-0 z-10 bg-shell-main text-left text-[10px] tracking-wide text-muted-foreground uppercase">
        <tr className="border-b border-border">
          <th className="w-16 py-2 pl-3 font-medium">时间</th>
          <th className="w-16 py-2 font-medium">方法</th>
          <th className="w-14 py-2 font-medium">状态</th>
          <th className="py-2 font-medium">URL</th>
          <th className="w-20 py-2 text-right font-medium">耗时</th>
          <th className="w-16 py-2 pr-3 text-right font-medium">大小</th>
        </tr>
      </thead>
      <tbody>
        {entries.map((entry) => (
          <tr
            key={entry.id}
            className={`cursor-pointer border-b border-border/60 hover:bg-muted/50 ${
              selectedId === entry.id ? "bg-accent/70" : ""
            }`}
            onClick={() => onSelect(entry.id)}
          >
            <td className="py-2 pl-3 font-mono text-[10px] text-muted-foreground">
          {formatClock(entry.capturedAt)}
            </td>
            <td className={`py-2 font-semibold ${methodColor(entry.method)}`}>
              {entry.method}
            </td>
            <td className="py-2">
              {entry.statusCode ? (
                <span className={`rounded px-1.5 py-0.5 font-semibold tabular-nums ${statusSurface(entry.statusCode)}`}>
                  {entry.statusCode}
                </span>
              ) : (
                <span className="text-muted-foreground">-</span>
              )}
            </td>
            <td className="max-w-0 truncate py-2 pr-2" title={entry.url}>
              <span className="flex items-center gap-1.5">
                {entry.mode === "tunnel" ? (
                  <span className="rounded bg-muted px-1 text-[9px] tracking-wide uppercase">
                    tunnel
                  </span>
                ) : entry.decrypted ? (
                  <span className="rounded bg-status-success/15 px-1 text-[9px] tracking-wide text-status-success uppercase">
                    mitm
                  </span>
                ) : null}
                <span className="truncate font-mono">{entry.host}{entry.path}</span>
              </span>
            </td>
            <td className="py-2 text-right font-mono tabular-nums text-muted-foreground">
              {formatDuration(entry.durationMs)}
            </td>
            <td className="py-2 pr-3 text-right font-mono tabular-nums text-muted-foreground">
              {formatBytes(entry.responseBodySize)}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function ProxyEntryView({ detail }: { detail: ProxyEntryDetail }) {
  return (
    <Tabs defaultValue="overview" className="flex min-h-0 flex-1 flex-col gap-0">
      <div className="mb-3 flex flex-wrap items-center gap-2">
        <span className={`rounded px-1.5 py-0.5 text-xs font-semibold ${methodColor(detail.method)}`}>
          {detail.method}
        </span>
        <span className="min-w-0 flex-1 truncate font-mono text-xs" title={detail.url}>
          {detail.url}
        </span>
        <span className="text-xs text-muted-foreground">
          {detail.statusCode ?? "-"} · {formatDuration(detail.durationMs)}
        </span>
      </div>
      <TabsList variant="line" className="mb-2 h-8 justify-start">
        <TabsTrigger value="overview">概览</TabsTrigger>
        <TabsTrigger value="request">请求</TabsTrigger>
        <TabsTrigger value="response">响应</TabsTrigger>
      </TabsList>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <TabsContent value="overview" className="mt-0 flex flex-col gap-3">
          <InfoGrid
            rows={[
              ["模式", detail.mode],
              ["已解密", detail.decrypted ? "是" : "否"],
              ["Content-Type", detail.contentType ?? "-"],
              ["请求体大小", formatBytes(detail.requestBodySize)],
              ["响应体大小", formatBytes(detail.responseBodySize)],
              ["TTFB", detail.ttfbMs != null ? formatDuration(detail.ttfbMs) : "-"],
              ["错误", detail.error ?? "-"],
            ]}
          />
          <HeaderTable title="请求头" headers={detail.requestHeaders} />
          <HeaderTable title="响应头" headers={detail.responseHeaders} />
        </TabsContent>
        <TabsContent value="request" className="mt-0 flex flex-col gap-3">
          <HeaderTable title="请求头" headers={detail.requestHeaders} />
          <BodyBlock title="请求体" body={detail.requestBody} />
        </TabsContent>
        <TabsContent value="response" className="mt-0 flex flex-col gap-3">
          <HeaderTable title="响应头" headers={detail.responseHeaders} />
          <BodyBlock title="响应体" body={detail.responseBody} />
        </TabsContent>
      </div>
    </Tabs>
  );
}

function InfoGrid({ rows }: { rows: [string, string][] }) {
  return (
    <div className="grid gap-x-4 gap-y-1.5 rounded-lg border border-border p-3 text-xs sm:grid-cols-2">
      {rows.map(([label, value]) => (
        <div key={label} className="flex min-w-0 gap-2">
          <span className="w-28 shrink-0 text-muted-foreground">{label}</span>
          <span className="min-w-0 break-all font-mono">{value}</span>
        </div>
      ))}
    </div>
  );
}

function HeaderTable({ title, headers }: { title: string; headers: { key: string; value: string }[] }) {
  return (
    <section className="flex flex-col gap-1.5">
      <h4 className="text-xs font-medium">{title}</h4>
      {headers.length === 0 ? (
        <p className="text-xs text-muted-foreground">（空）</p>
      ) : (
        <div className="overflow-hidden rounded-lg border border-border">
          {headers.map((header, index) => (
            <div
              key={`${header.key}-${index}`}
              className="flex gap-3 border-b border-border/60 px-3 py-1.5 last:border-0"
            >
              <span className="w-44 shrink-0 break-all font-mono text-[11px] text-muted-foreground">
                {header.key}
              </span>
              <span className="min-w-0 break-all font-mono text-[11px]">{header.value}</span>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

function BodyBlock({ title, body }: { title: string; body: { encoding: string; content: string; truncated: boolean; totalBytes: number } }) {
  return (
    <section className="flex flex-col gap-1.5">
      <div className="flex items-center gap-2">
        <h4 className="text-xs font-medium">{title}</h4>
        <span className="text-[11px] text-muted-foreground">
          {formatBytes(body.totalBytes)}
          {body.truncated ? " · 已截断" : ""}
          {body.encoding === "base64" ? " · base64" : ""}
        </span>
      </div>
      {body.content ? (
        <pre className="max-h-80 overflow-auto rounded-lg bg-muted/60 px-3 py-2 font-mono text-[11px] whitespace-pre-wrap">
          {body.content}
        </pre>
      ) : (
        <p className="text-xs text-muted-foreground">（空）</p>
      )}
    </section>
  );
}

function formatClock(ms: number): string {
  const date = new Date(ms);
  return `${String(date.getHours()).padStart(2, "0")}:${String(date.getMinutes()).padStart(2, "0")}:${String(date.getSeconds()).padStart(2, "0")}`;
}

function formatTime(ms: number): string {
  return new Date(ms).toLocaleString();
}
