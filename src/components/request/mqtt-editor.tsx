import { useState } from "react";
import { PlusIcon, SendIcon, Trash2Icon } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { SelectField } from "@/components/ui/select-field";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { mqttSubscribe, mqttUnsubscribe } from "@/lib/api";
import { patchDocument } from "@/lib/request-config";
import { docBool, docNumber, docString, errorMessage } from "@/lib/protocol";
import { useSessionStore } from "@/stores/session-store";
import type { RequestTab } from "@/stores/tabs-store";
import { useTabsStore } from "@/stores/tabs-store";

type SubscriptionRow = { topic: string; qos: number };

function subscriptionsOf(document: Record<string, unknown>): SubscriptionRow[] {
  const raw = document.subscriptions;
  if (!Array.isArray(raw)) return [];
  return raw
    .filter((item): item is Record<string, unknown> => !!item && typeof item === "object")
    .map((item) => ({
      topic: typeof item.topic === "string" ? item.topic : "",
      qos: typeof item.qos === "number" ? item.qos : 0,
    }));
}

/** MQTT 请求编辑器：连接参数、订阅列表与发布默认值。 */
export function MqttEditor({ tab }: { tab: RequestTab }) {
  const [section, setSection] = useState("connection");
  const document = tab.document;
  const session = useSessionStore((state) => state.byTab[tab.key]);
  const connected = session?.status === "open";
  const subscriptions = subscriptionsOf(document);

  const update = (patch: Parameters<typeof patchDocument>[1]) => {
    useTabsStore.getState().updateDocument(tab.key, patchDocument(document, patch));
  };

  const setSubscriptions = (next: SubscriptionRow[]) => update({ subscriptions: next });

  const addSubscription = async () => {
    const next = [...subscriptions, { topic: "", qos: 0 }];
    setSubscriptions(next);
  };

  const removeSubscription = async (index: number) => {
    const row = subscriptions[index];
    const next = subscriptions.filter((_, itemIndex) => itemIndex !== index);
    setSubscriptions(next);
    if (connected && row?.topic.trim()) {
      try {
        await mqttUnsubscribe({
          connectionId: session?.connectionId ?? "",
          topic: row.topic.trim(),
        });
      } catch (error) {
        toast.error(errorMessage(error));
      }
    }
  };

  const applySubscriptions = async () => {
    if (!session?.connectionId) return;
    try {
      for (const row of subscriptions) {
        if (row.topic.trim()) {
          await mqttSubscribe({
            connectionId: session.connectionId,
            topic: row.topic.trim(),
            qos: row.qos,
          });
        }
      }
      toast.success("已应用订阅列表");
    } catch (error) {
      toast.error(errorMessage(error));
    }
  };

  return (
    <Tabs
      value={section}
      onValueChange={(value) => setSection(String(value))}
      className="flex min-h-0 flex-1 flex-col gap-0"
    >
      <TabsList variant="line" className="h-9 w-full shrink-0 justify-start border-b border-border px-3">
        <TabsTrigger value="connection">连接</TabsTrigger>
        <TabsTrigger value="subscriptions">
          订阅{subscriptions.length > 0 ? ` (${subscriptions.length})` : ""}
        </TabsTrigger>
        <TabsTrigger value="publish">发布默认值</TabsTrigger>
      </TabsList>

      <div className="min-h-0 flex-1 overflow-y-auto p-3">
        <TabsContent value="connection" className="mt-0 flex flex-col gap-4">
          <div className="grid gap-3 md:grid-cols-2">
            <label className="flex flex-col gap-1.5 text-xs font-medium text-muted-foreground">
              Client ID
              <Input
                className="font-mono text-xs"
                value={docString(document, "clientId")}
                placeholder="留空则由后端生成"
                onChange={(event) => update({ clientId: event.target.value })}
              />
            </label>
            <label className="flex flex-col gap-1.5 text-xs font-medium text-muted-foreground">
              协议版本
              <SelectField
                value={docNumber(document, "protocolLevel", 4) === 5 ? "5" : "4"}
                onValueChange={(value) =>
                  update({ protocolLevel: value === "5" ? 5 : 4 })
                }
                options={[
                  { value: "4", label: "MQTT 3.1.1" },
                  { value: "5", label: "MQTT 5.0" },
                ]}
              />
            </label>
            <label className="flex flex-col gap-1.5 text-xs font-medium text-muted-foreground">
              用户名
              <Input
                className="font-mono text-xs"
                value={docString(document, "username")}
                placeholder="可留空，支持 {{variable}}"
                onChange={(event) => update({ username: event.target.value })}
              />
            </label>
            <label className="flex flex-col gap-1.5 text-xs font-medium text-muted-foreground">
              密码
              <Input
                className="font-mono text-xs"
                type="password"
                value={docString(document, "password")}
                placeholder="可留空，支持 {{variable}}"
                onChange={(event) => update({ password: event.target.value })}
              />
            </label>
            <label className="flex flex-col gap-1.5 text-xs font-medium text-muted-foreground">
              Keep Alive（秒）
              <Input
                type="number"
                min={1}
                max={65535}
                value={docNumber(document, "keepAliveSecs", 60)}
                onChange={(event) =>
                  update({ keepAliveSecs: Number(event.target.value) || 60 })
                }
              />
            </label>
          </div>
          <label className="flex items-center gap-2 text-xs">
            <input
              type="checkbox"
              className="size-3.5 accent-primary"
              checked={document.cleanSession !== false}
              onChange={(event) => update({ cleanSession: event.target.checked })}
            />
            使用 Clean Session / Clean Start
          </label>
          <label className="flex items-center gap-2 text-xs">
            <input
              type="checkbox"
              className="size-3.5 accent-primary"
              checked={docBool(document, "tlsEnabled")}
              onChange={(event) => update({ tlsEnabled: event.target.checked })}
            />
            启用 TLS（mqtts:// 与 wss:// 始终使用 TLS）
          </label>
          <p className="text-[11px] leading-relaxed text-muted-foreground">
            连接前会把 Broker URL、Client ID、用户名、密码与订阅主题里的 {"{{variable}}"}{" "}
            按当前环境替换。
          </p>
        </TabsContent>

        <TabsContent value="subscriptions" className="mt-0 flex flex-col gap-2">
          {subscriptions.length === 0 ? (
            <p className="text-xs text-muted-foreground">
              还没有订阅。连接 Broker 时会把这里的主题一起订阅。
            </p>
          ) : null}
          {subscriptions.map((row, index) => (
            <div key={index} className="flex items-center gap-2">
              <Input
                className="min-w-0 flex-1 font-mono text-xs"
                value={row.topic}
                placeholder="topic/with/wildcards 或 {{baseTopic}}/events"
                onChange={(event) => {
                  const next = subscriptions.map((item, itemIndex) =>
                    itemIndex === index ? { ...item, topic: event.target.value } : item,
                  );
                  setSubscriptions(next);
                }}
              />
              <SelectField
                className="w-28 shrink-0"
                value={String(row.qos)}
                onValueChange={(value) => {
                  const next = subscriptions.map((item, itemIndex) =>
                    itemIndex === index ? { ...item, qos: Number(value) } : item,
                  );
                  setSubscriptions(next);
                }}
                options={[
                  { value: "0", label: "QoS 0" },
                  { value: "1", label: "QoS 1" },
                  { value: "2", label: "QoS 2" },
                ]}
              />
              <Button
                variant="ghost"
                size="icon-sm"
                title="移除订阅"
                onClick={() => void removeSubscription(index)}
              >
                <Trash2Icon />
              </Button>
            </div>
          ))}
          <div className="flex gap-2">
            <Button variant="outline" size="sm" onClick={() => void addSubscription()}>
              <PlusIcon data-icon="inline-start" />
              添加订阅
            </Button>
            {connected ? (
              <Button variant="outline" size="sm" onClick={() => void applySubscriptions()}>
                <SendIcon data-icon="inline-start" />
                应用到当前连接
              </Button>
            ) : null}
          </div>
        </TabsContent>

        <TabsContent value="publish" className="mt-0 flex flex-col gap-3">
          <label className="flex flex-col gap-1.5 text-xs font-medium text-muted-foreground">
            默认发布主题
            <Input
              className="font-mono text-xs"
              value={publishTopic(document)}
              placeholder="devices/{{deviceId}}/command"
              onChange={(event) =>
                update({
                  publishDefaults: {
                    ...publishDefaults(document),
                    topic: event.target.value,
                  },
                })
              }
            />
          </label>
          <div className="grid gap-3 md:grid-cols-2">
            <label className="flex flex-col gap-1.5 text-xs font-medium text-muted-foreground">
              默认 QoS
              <SelectField
                value={String(publishDefaults(document).qos)}
                onValueChange={(value) =>
                  update({
                    publishDefaults: {
                      ...publishDefaults(document),
                      qos: Number(value),
                    },
                  })
                }
                options={[
                  { value: "0", label: "QoS 0" },
                  { value: "1", label: "QoS 1" },
                  { value: "2", label: "QoS 2" },
                ]}
              />
            </label>
            <label className="flex items-center gap-2 self-end text-xs">
              <input
                type="checkbox"
                className="size-3.5 accent-primary"
                checked={publishDefaults(document).retain}
                onChange={(event) =>
                  update({
                    publishDefaults: {
                      ...publishDefaults(document),
                      retain: event.target.checked,
                    },
                  })
                }
              />
              Retain
            </label>
          </div>
          <p className="text-[11px] leading-relaxed text-muted-foreground">
            这些值会预填到连接后的「发布」输入框，发送时仍可临时修改主题、QoS 与 Retain。
          </p>
        </TabsContent>
      </div>
    </Tabs>
  );
}

function publishDefaults(document: Record<string, unknown>): {
  topic: string;
  qos: number;
  retain: boolean;
} {
  const raw = document.publishDefaults;
  if (!raw || typeof raw !== "object") return { topic: "", qos: 0, retain: false };
  const value = raw as Record<string, unknown>;
  return {
    topic: typeof value.topic === "string" ? value.topic : "",
    qos: typeof value.qos === "number" ? value.qos : 0,
    retain: value.retain === true,
  };
}

function publishTopic(document: Record<string, unknown>): string {
  return publishDefaults(document).topic;
}
