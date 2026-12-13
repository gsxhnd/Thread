import { useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  ArchiveRestoreIcon,
  DownloadCloudIcon,
  MoreHorizontalIcon,
  UploadIcon,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  collectionImportCurl,
  collectionImportHar,
  collectionImportOpenapi,
  collectionImportPostman,
  workspaceBackup,
  workspaceRestore,
} from "@/lib/api";
import { useAppStore } from "@/stores/app-store";
import { useTabsStore } from "@/stores/tabs-store";
import { useUiStore } from "@/stores/ui-store";

/** 工作区级操作：导入集合、备份与恢复。 */
export function WorkspaceActions() {
  const refresh = useAppStore((state) => state.refresh);
  const selectedCollectionPath = useUiStore((state) => state.selectedCollectionPath);
  const [curlOpen, setCurlOpen] = useState(false);

  const parentPath = selectedCollectionPath;

  const importFile = async (
    kind: "postman" | "openapi" | "har",
    extensions: string[],
  ) => {
    const path = await openDialog({
      multiple: false,
      filters: [{ name: kind.toUpperCase(), extensions }],
    });
    if (typeof path !== "string") return;
    try {
      const result =
        kind === "postman"
          ? await collectionImportPostman({ parentPath, filePath: path })
          : kind === "openapi"
            ? await collectionImportOpenapi({ parentPath, filePath: path })
            : await collectionImportHar({ parentPath, filePath: path });
      await refresh();
      toast.success(
        `已导入 ${result.requestCount} 个请求到 ${result.collectionPath}${result.redactedValues > 0 ? `（脱敏 ${result.redactedValues} 个凭据字段）` : ""}`,
      );
      useUiStore.getState().setView("request");
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    }
  };

  const handleBackup = async () => {
    const destination = await openDialog({ directory: true, multiple: false });
    if (typeof destination !== "string") return;
    try {
      const result = await workspaceBackup(destination);
      toast.success(
        `已备份 ${result.fileCount} 个文件（${formatBytes(result.totalBytes)}）到 ${result.path}`,
      );
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    }
  };

  const handleRestore = async () => {
    const backupPath = await openDialog({ directory: true, multiple: false });
    if (typeof backupPath !== "string") return;
    const destinationParent = await openDialog({ directory: true, multiple: false });
    if (typeof destinationParent !== "string") return;
    try {
      const result = await workspaceRestore({ backupPath, destinationParent });
      useTabsStore.getState().closeAll();
      await useAppStore.getState().bootstrap();
      useUiStore.getState().setView("request");
      toast.success(
        `已恢复 ${result.fileCount} 个文件到 ${result.workspacePath}`,
      );
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    }
  };

  return (
    <>
      <ContextMenu>
        <ContextMenuTrigger>
          <Button variant="ghost" size="icon-xs" title="导入、备份与恢复">
            <MoreHorizontalIcon />
          </Button>
        </ContextMenuTrigger>
        <ContextMenuContent>
          <ContextMenuItem onClick={() => void importFile("postman", ["json"])}>
            <UploadIcon /> 导入 Postman Collection
          </ContextMenuItem>
          <ContextMenuItem onClick={() => void importFile("openapi", ["json", "yaml", "yml"])}>
            <UploadIcon /> 导入 OpenAPI 3.x
          </ContextMenuItem>
          <ContextMenuItem onClick={() => void importFile("har", ["har", "json"])}>
            <UploadIcon /> 导入 HAR
          </ContextMenuItem>
          <ContextMenuItem onClick={() => setCurlOpen(true)}>
            <UploadIcon /> 导入 cURL 命令
          </ContextMenuItem>
          <ContextMenuSeparator />
          <ContextMenuItem onClick={() => void handleBackup()}>
            <DownloadCloudIcon /> 备份工作区…
          </ContextMenuItem>
          <ContextMenuItem onClick={() => void handleRestore()}>
            <ArchiveRestoreIcon /> 从备份恢复…
          </ContextMenuItem>
        </ContextMenuContent>
      </ContextMenu>

      <CurlImportDialog
        open={curlOpen}
        parentPath={parentPath}
        onOpenChange={setCurlOpen}
        onImported={async () => {
          await refresh();
          useUiStore.getState().setView("request");
        }}
      />
    </>
  );
}

function CurlImportDialog({
  open,
  parentPath,
  onOpenChange,
  onImported,
}: {
  open: boolean;
  parentPath: string | null;
  onOpenChange: (open: boolean) => void;
  onImported: () => void | Promise<void>;
}) {
  const [command, setCommand] = useState("");
  const [busy, setBusy] = useState(false);

  const submit = async () => {
    if (!command.trim() || busy) return;
    setBusy(true);
    try {
      const result = await collectionImportCurl({
        parentPath,
        command: command.trim(),
      });
      toast.success(
        `已从 cURL 导入 ${result.requestCount} 个请求到 ${result.collectionPath}`,
      );
      setCommand("");
      onOpenChange(false);
      await onImported();
    } catch (error) {
      toast.error(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-2xl">
        <DialogHeader>
          <DialogTitle>导入 cURL 命令</DialogTitle>
          <DialogDescription>
            粘贴一条以 curl 开头的命令。不支持 shell 操作符；文件上传字段需要导入后重新选择文件。
          </DialogDescription>
        </DialogHeader>
        <textarea
          className="min-h-48 w-full resize-y rounded-lg border border-input bg-background px-3 py-2 font-mono text-xs focus:border-ring focus:ring-3 focus:ring-ring/50 focus:outline-none"
          value={command}
          placeholder="curl -X POST 'https://api.example.com/users' -H 'Content-Type: application/json' -d '{&quot;name&quot;:&quot;Ada&quot;}'"
          onChange={(event) => setCommand(event.target.value)}
        />
        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            取消
          </Button>
          <Button disabled={!command.trim() || busy} onClick={() => void submit()}>
            导入
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value < 10 && unit > 0 ? value.toFixed(1) : Math.round(value)} ${units[unit]}`;
}
