import { useEffect, useState } from "react";
import { Loader2Icon } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { collectionGet, collectionUpdate } from "@/lib/api";
import type { AuthSpec, CollectionDetail, KeyValue } from "@/lib/api";
import { normalizeAuth, normalizeKeyValues } from "@/lib/request-config";
import { useAppStore } from "@/stores/app-store";
import { AuthEditor } from "@/components/request/auth-editor";
import { KeyValueEditor } from "@/components/request/key-value-editor";

/** 集合级设置：名称、描述、认证、共享 Headers 与前后置脚本。 */
export function CollectionSettingsDialog({
  path,
  onOpenChange,
}: {
  path: string | null;
  onOpenChange: (open: boolean) => void;
}) {
  const refresh = useAppStore((state) => state.refresh);
  const [detail, setDetail] = useState<CollectionDetail | null>(null);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [auth, setAuth] = useState<AuthSpec>({ type: "inherit" });
  const [headers, setHeaders] = useState<KeyValue[]>([]);
  const [preScript, setPreScript] = useState("");
  const [postScript, setPostScript] = useState("");
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!path) {
      setDetail(null);
      return;
    }
    setLoading(true);
    collectionGet(path)
      .then((loaded) => {
        setDetail(loaded);
        setName(loaded.name);
        setDescription(loaded.description ?? "");
        setAuth(normalizeAuth(loaded.auth));
        setHeaders(normalizeKeyValues(loaded.headers));
        setPreScript(loaded.preScript ?? "");
        setPostScript(loaded.postScript ?? "");
      })
      .catch((error) => {
        toast.error(error instanceof Error ? error.message : String(error));
      })
      .finally(() => setLoading(false));
  }, [path]);

  const save = async () => {
    if (!path || busy) return;
    if (!name.trim()) {
      toast.error("集合名称不能为空");
      return;
    }
    setBusy(true);
    try {
      await collectionUpdate({
        path,
        name: name.trim(),
        description,
        auth,
        headers,
        preScript,
        postScript,
      });
      await refresh();
      toast.success("集合设置已保存");
      onOpenChange(false);
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog open={!!path} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[85vh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>集合设置</DialogTitle>
          <DialogDescription>
            集合级认证与 Headers 会被未显式覆盖的请求继承。脚本在当前版本只保存、不执行。
          </DialogDescription>
        </DialogHeader>

        {loading ? (
          <div className="flex items-center gap-2 py-8 text-xs text-muted-foreground">
            <Loader2Icon className="size-4 animate-spin" /> 读取集合…
          </div>
        ) : detail ? (
          <div className="flex flex-col gap-4">
            <div className="grid gap-3 sm:grid-cols-2">
              <label className="flex flex-col gap-1.5">
                <span className="text-xs font-medium text-muted-foreground">名称</span>
                <Input value={name} onChange={(event) => setName(event.target.value)} />
              </label>
              <label className="flex flex-col gap-1.5">
                <span className="text-xs font-medium text-muted-foreground">路径</span>
                <Input className="font-mono text-xs" value={detail.path} readOnly />
              </label>
            </div>
            <label className="flex flex-col gap-1.5">
              <span className="text-xs font-medium text-muted-foreground">描述</span>
              <textarea
                className="min-h-20 w-full resize-y rounded-lg border border-input bg-background px-3 py-2 text-xs focus:border-ring focus:ring-3 focus:ring-ring/50 focus:outline-none"
                value={description}
                onChange={(event) => setDescription(event.target.value)}
              />
            </label>
            <section className="flex flex-col gap-2 rounded-lg border border-border p-3">
              <h3 className="text-xs font-medium">认证（集合级默认）</h3>
              <AuthEditor auth={auth} onChange={setAuth} />
            </section>

            <section className="flex flex-col gap-2 rounded-lg border border-border p-3">
              <h3 className="text-xs font-medium">共享 Headers</h3>
              <KeyValueEditor
                items={headers}
                onChange={setHeaders}
                keyPlaceholder="Header 名称"
                valuePlaceholder="Header 值（支持 {{variable}}）"
                addLabel="添加共享 Header"
              />
            </section>

            <section className="grid gap-3 sm:grid-cols-2">
              <label className="flex flex-col gap-1.5">
                <span className="text-xs font-medium text-muted-foreground">
                  前置脚本（预留）
                </span>
                <textarea
                  className="min-h-32 w-full resize-y rounded-lg border border-input bg-background px-3 py-2 font-mono text-xs focus:border-ring focus:ring-3 focus:ring-ring/50 focus:outline-none"
                  value={preScript}
                  onChange={(event) => setPreScript(event.target.value)}
                />
              </label>
              <label className="flex flex-col gap-1.5">
                <span className="text-xs font-medium text-muted-foreground">
                  后置脚本（预留）
                </span>
                <textarea
                  className="min-h-32 w-full resize-y rounded-lg border border-input bg-background px-3 py-2 font-mono text-xs focus:border-ring focus:ring-3 focus:ring-ring/50 focus:outline-none"
                  value={postScript}
                  onChange={(event) => setPostScript(event.target.value)}
                />
              </label>
            </section>
          </div>
        ) : (
          <p className="text-xs text-muted-foreground">未找到集合。</p>
        )}

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            取消
          </Button>
          <Button disabled={!detail || busy} onClick={() => void save()}>
            保存集合设置
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
