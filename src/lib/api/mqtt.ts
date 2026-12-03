/** MQTT IPC 封装。 */
import { invokeCmd } from "./client";
import type { KeyValue, MqttSubscription } from "./types";

export interface MqttConnectPayload {
  brokerUrl: string;
  tlsEnabled?: boolean;
  clientId?: string;
  username?: string;
  password?: string;
  keepAliveSecs?: number;
  cleanSession?: boolean;
  protocolLevel?: 4 | 5;
  subscriptions?: MqttSubscription[];
  environmentPath?: string | null;
  collectionPath?: string | null;
}

export function mqttConnect(payload: MqttConnectPayload) {
  return invokeCmd<{ connectionId: string }>("mqtt_connect", payload);
}

export function mqttSubscribe(payload: {
  connectionId: string;
  topic: string;
  qos?: number;
}) {
  return invokeCmd<void>("mqtt_subscribe", payload);
}

export function mqttUnsubscribe(payload: { connectionId: string; topic: string }) {
  return invokeCmd<void>("mqtt_unsubscribe", payload);
}

export function mqttPublish(payload: {
  connectionId: string;
  topic: string;
  payload: string;
  qos?: number;
  retain?: boolean;
}) {
  return invokeCmd<void>("mqtt_publish", payload);
}

export function mqttDisconnect(connectionId: string) {
  return invokeCmd<void>("mqtt_disconnect", { connectionId });
}

export function mqttListConnections() {
  return invokeCmd<{ connectionId: string; brokerUrl: string }[]>(
    "mqtt_list_connections",
  );
}

export type { KeyValue };
