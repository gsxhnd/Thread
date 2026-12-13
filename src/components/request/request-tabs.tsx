import { useState } from "react";
import { SendIcon, XIcon, Loader2Icon, Code2Icon } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { SelectField } from "@/components/ui/select-field";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { HTTP_METHODS, methodColor } from "@/lib/format";
import { cn } from "@/lib/utils";
import { useResponseStore } from "@/stores/response-store";
import { useTabsStore, type RequestTab } from "@/stores/tabs-store";
import { patchDocument } from "@/lib/request-config";
import { VariableInput } from "./variable-input";
import { useSendRequest } from "./use-send-request";
import { CodegenDialog } from "./codegen-dialog";
import { GraphqlActionBar, GrpcActionBar, MqttActionBar, SaveRequestButton, WebsocketActionBar } from "./protocol-bar";

function protocolBadge(protocol: string) {
  if (protocol === "graphql") return "GQL";
  if (protocol === "websocket") return "WS";
  if (protocol === "grpc") return "gRPC";
  if (protocol === "mqtt") return "MQTT";
  return protocol;
}
export function RequestTabs() {
  const tabs = useTabsStore((state) => state.tabs);
  const activeKey = useTabsStore((state) => state.activeKey);
  const setActive = useTabsStore((state) => state.setActive);
  const closeTab = useTabsStore((state) => state.closeTab);
  const closeOthers = useTabsStore((state) => state.closeOthers);
  const closeAll = useTabsStore((state) => state.closeAll);

  if (tabs.length === 0) return null;

  return (
    <div className="request-tabbar flex shrink-0 items-end overflow-x-auto">
      {tabs.map((tab) => {
        const active = tab.key === activeKey;
        return (
          <ContextMenu key={tab.key}>
          <ContextMenuTrigger
            className={cn(
              "request-tab group flex shrink-0 items-center gap-1 text-sm",
              active && "is-active",
            )}
          >
            <button
              type="button"
              className="flex max-w-56 items-center gap-1.5 py-1.5"
              title={tab.path ?? "未保存的草稿"}
              onClick={() => setActive(tab.key)}
            >
              <span
                className={cn("method-tag", methodColor(tab.document.method))}
              >
                {tab.protocol === "http" ? (tab.document.method ?? "GET") : protocolBadge(tab.protocol)}
              </span>
              <span className="truncate">{tab.name}</span>
              {tab.dirty ? (
                <span className="size-1.5 rounded-full bg-notice" title="未保存" />
              ) : null}
            </button>
            <button
              type="button"
              className={cn(
                "rounded-md p-0.5 text-muted-foreground hover:bg-muted hover:text-foreground",
                active ? "opacity-100" : "opacity-0 group-hover:opacity-100",
              )}
              title="关闭标签页"
              onClick={() => closeTab(tab.key)}
            >
              <XIcon className="size-3" />
            </button>
          </ContextMenuTrigger>
          <ContextMenuContent>
            <ContextMenuItem onClick={() => closeTab(tab.key)}>关闭</ContextMenuItem>
            <ContextMenuItem onClick={() => closeOthers(tab.key)}>关闭其他</ContextMenuItem>
            <ContextMenuSeparator />
            <ContextMenuItem onClick={() => closeAll()}>关闭全部</ContextMenuItem>
          </ContextMenuContent>
          </ContextMenu>
        );
      })}
    </div>
  );
}

/** 激活标签页的操作栏。HTTP 保留方法/URL；其他协议各自连接或发送。 */
export function RequestActionBar({ tab }: { tab: RequestTab }) {
  if (tab.protocol === "graphql") return <GraphqlActionBar tab={tab} />;
  if (tab.protocol === "websocket") return <WebsocketActionBar tab={tab} />;
  if (tab.protocol === "grpc") return <GrpcActionBar tab={tab} />;
  if (tab.protocol === "mqtt") return <MqttActionBar tab={tab} />;
  return <HttpActionBar tab={tab} />;
}

function HttpActionBar({ tab }: { tab: RequestTab }) {
  const { send, cancel } = useSendRequest();
  const responseState = useResponseStore((state) => state.byTab[tab.key]);
  const [codegenOpen, setCodegenOpen] = useState(false);
  const sending = responseState?.status === "loading";
  const document = tab.document;

  const update = (patch: Parameters<typeof patchDocument>[1]) => {
    useTabsStore.getState().updateDocument(tab.key, patchDocument(document, patch));
  };

  const handleSend = async () => {
    if (sending && responseState?.status === "loading") {
      await cancel(responseState.taskId);
      return;
    }
    const response = await send(tab.key);
    if (!response) {
      const failed = useResponseStore.getState().byTab[tab.key];
      if (failed && failed.status === "error") {
        toast.error(`${failed.code}: ${failed.message}`);
      }
    }
  };

  return (
    <div className="command-bar flex shrink-0 items-center">
      {/* 地址栏：方法与 URL 属于同一个输入组，发送按钮紧贴其后 */}
      <div className="url-field flex min-w-0 flex-1 items-center [&_[data-slot=input]]:rounded-none [&_[data-slot=input]]:border-0 [&_[data-slot=input]]:bg-transparent [&_[data-slot=input]]:shadow-none [&_[data-slot=input]]:focus-visible:ring-0">
        <SelectField
          aria-label="请求方法"
          className={cn(
            "w-[6.25rem] shrink-0 rounded-none border-0 bg-transparent font-semibold shadow-none focus-visible:ring-0 dark:bg-transparent",
            methodColor(document.method),
          )}
          value={document.method ?? "GET"}
          onValueChange={(method) => update({ method })}
          options={HTTP_METHODS.map((method) => ({ value: method, label: method }))}
        />
        <span className="h-4 w-px shrink-0 bg-border" />
        <VariableInput
          className="min-w-0 flex-1"
          inputClassName="font-mono text-xs"
          value={document.url ?? ""}
          placeholder="https://api.example.com/users 或 {{baseUrl}}/users"
          withPicker
          onValueChange={(url) => update({ url })}
          onKeyDown={(event) => {
            if (event.key === "Enter") void handleSend();
          }}
        />
      </div>

      <Button
        variant={sending ? "destructive" : "default"}
        className={cn("send-button", sending && "is-stop")}
        onClick={() => void handleSend()}
        disabled={!document.url?.trim() && !sending}
        title={sending ? "取消请求" : "发送请求（Enter）"}
      >
        {sending ? (
          <Loader2Icon data-icon="inline-start" className="animate-spin" />
        ) : (
          <SendIcon data-icon="inline-start" />
        )}
        {sending ? "取消" : "发送"}
      </Button>

      {/* 次要操作靠右：Postman 把保存、生成代码这类放在地址栏行尾 */}
      <div className="command-actions ml-auto flex shrink-0 items-center gap-1">
        <Button
          variant="ghost"
          size="icon-sm"
          disabled={!document.url?.trim()}
          title="生成 cURL / JavaScript / Python / Go / Java 代码"
          onClick={() => setCodegenOpen(true)}
        >
          <Code2Icon />
        </Button>
        <SaveRequestButton tab={tab} />
      </div>
      <CodegenDialog open={codegenOpen} onOpenChange={setCodegenOpen} tab={tab} />
    </div>
  );
}
