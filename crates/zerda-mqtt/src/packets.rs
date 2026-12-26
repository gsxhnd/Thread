//! MQTT 3.1.1 / 5.0 的编解码、确认报文和发布订阅。
use bytes::{Bytes, BytesMut};
use mqtt_codec::{Decoder, Encoder, v4, v5};
use zerda_net::error::{AppError, AppResult};

use super::{
    AckInfo, ConnAckInfo, Incoming, MqttConnect, MqttSink, Published, Session, Version,
    emit_message, emit_status, transport,
};

enum Outgoing {
    V4(v4::Packet),
    V5(Box<v5::Packet>),
}

impl Outgoing {
    fn v5(packet: v5::Packet) -> Self {
        Self::V5(Box::new(packet))
    }
}

pub(super) fn decode_one(
    version: Version,
    max_packet: u32,
    buf: &mut BytesMut,
) -> AppResult<Option<Incoming>> {
    let packet = match version {
        Version::V4 => v4::MqttCodec::new()
            .decode(buf)
            .map_err(codec_error)?
            .map(incoming_v4),
        Version::V5 => v5_codec(max_packet)
            .decode(buf)
            .map_err(codec_error)?
            .map(incoming_v5),
    };
    Ok(packet)
}

fn v5_codec(max_packet: u32) -> v5::MqttCodec {
    let mut codec = v5::MqttCodec::new();
    if max_packet > 0 {
        codec.set_max_packet_size(max_packet);
    }
    codec
}

fn incoming_v4(packet: v4::Packet) -> Incoming {
    use v4::Packet;
    match packet {
        Packet::ConnAck(ack) => Incoming::ConnAck(ConnAckInfo {
            ok: ack.return_code.is_success(),
            reason: ack.return_code.to_string(),
            server_keep_alive: None,
            max_packet_size: None,
        }),
        Packet::Publish(publish) => Incoming::Publish(Published {
            topic: publish.topic_name,
            payload: publish.payload,
            qos: u8::from(publish.qos),
            retain: publish.retain,
            packet_id: publish.packet_id,
        }),
        Packet::PubAck(ack) => Incoming::PubAck(ack.packet_id),
        Packet::PubRec(ack) => Incoming::PubRec(ack.packet_id),
        Packet::PubRel(ack) => Incoming::PubRel(ack.packet_id),
        Packet::PubComp(ack) => Incoming::PubComp(ack.packet_id),
        Packet::SubAck(ack) => {
            let ok = ack.return_codes.iter().all(|code| code.is_success());
            let detail = ack
                .return_codes
                .iter()
                .map(|code| code.as_u8().to_string())
                .collect::<Vec<_>>()
                .join(",");
            Incoming::SubAck(AckInfo {
                packet_id: ack.packet_id,
                ok,
                detail,
            })
        }
        Packet::UnsubAck(ack) => Incoming::UnsubAck(ack.packet_id),
        Packet::PingResp(_) => Incoming::PingResp,
        Packet::Disconnect(_) => Incoming::Disconnect(String::new()),
        Packet::Connect(_) | Packet::Subscribe(_) | Packet::Unsubscribe(_) | Packet::PingReq(_) => {
            Incoming::Disconnect("unexpected packet from broker".into())
        }
    }
}

fn incoming_v5(packet: v5::Packet) -> Incoming {
    use v5::Packet;
    match packet {
        Packet::ConnAck(ack) => Incoming::ConnAck(ConnAckInfo {
            ok: ack.reason_code == v5::ReasonCode::Success,
            reason: format!("{:?}", ack.reason_code),
            server_keep_alive: ack.properties.server_keep_alive,
            max_packet_size: ack.properties.maximum_packet_size,
        }),
        Packet::Publish(publish) => Incoming::Publish(Published {
            topic: publish.topic_name,
            payload: publish.payload,
            qos: u8::from(publish.qos),
            retain: publish.retain,
            packet_id: publish.packet_id,
        }),
        Packet::PubAck(ack) => Incoming::PubAck(ack.packet_id),
        Packet::PubRec(ack) => Incoming::PubRec(ack.packet_id),
        Packet::PubRel(ack) => Incoming::PubRel(ack.packet_id),
        Packet::PubComp(ack) => Incoming::PubComp(ack.packet_id),
        Packet::SubAck(ack) => {
            let ok = ack.reason_codes.iter().all(|code| code.is_success());
            let detail = ack
                .reason_codes
                .iter()
                .map(|code| format!("{code:?}"))
                .collect::<Vec<_>>()
                .join(",");
            Incoming::SubAck(AckInfo {
                packet_id: ack.packet_id,
                ok,
                detail,
            })
        }
        Packet::UnsubAck(ack) => Incoming::UnsubAck(ack.packet_id),
        Packet::PingResp(_) => Incoming::PingResp,
        Packet::Disconnect(packet) => Incoming::Disconnect(format!("{:?}", packet.reason_code)),
        Packet::Auth(_) => Incoming::Auth,
        Packet::Connect(_) | Packet::Subscribe(_) | Packet::Unsubscribe(_) | Packet::PingReq(_) => {
            Incoming::Disconnect("unexpected packet from broker".into())
        }
    }
}

impl Session {
    /// 仅 DISCONNECT 返回关闭原因，其余报文处理后继续读取。
    pub(super) async fn on_packet(
        &mut self,
        id: &str,
        sink: &MqttSink,
        packet: Incoming,
    ) -> AppResult<Option<String>> {
        match packet {
            Incoming::Publish(publish) => {
                match (publish.qos, publish.packet_id) {
                    (1, Some(id)) => self.write_packet(puback(self.version, id)).await?,
                    (2, Some(id)) => self.write_packet(pubrec(self.version, id)).await?,
                    _ => {}
                }
                emit_message(
                    sink,
                    id,
                    "in",
                    &publish.topic,
                    &publish.payload,
                    publish.qos,
                    publish.retain,
                );
            }
            Incoming::PubRec(id) => self.write_packet(pubrel(self.version, id)).await?,
            Incoming::PubRel(id) => self.write_packet(pubcomp(self.version, id)).await?,
            Incoming::SubAck(ack) => {
                let detail = match self.pending_sub.remove(&ack.packet_id) {
                    Some(topic) => format!("{topic} {}", ack.detail),
                    None => ack.detail,
                };
                emit_status(
                    sink,
                    id,
                    if ack.ok { "subscribed" } else { "rejected" },
                    Some(detail),
                );
            }
            Incoming::UnsubAck(packet_id) => {
                emit_status(sink, id, "unsubscribed", Some(packet_id.to_string()))
            }
            Incoming::Disconnect(reason) => return Ok(Some(reason)),
            Incoming::Auth => return Err(AppError::Validation("暂不支持 MQTT 扩展认证".into())),
            Incoming::ConnAck(_) | Incoming::PingResp => {}
            Incoming::PubAck(packet_id) => tracing::debug!(packet_id, "mqtt puback"),
            Incoming::PubComp(packet_id) => tracing::debug!(packet_id, "mqtt pubcomp"),
        }
        Ok(None)
    }

    async fn write_packet(&mut self, packet: Outgoing) -> AppResult<()> {
        let bytes = encode(self.version, self.max_packet, packet)?;
        transport::write_bytes(&mut self.writer, bytes.freeze()).await
    }

    pub(super) async fn send_connect(&mut self, config: &MqttConnect) -> AppResult<()> {
        let packet = match self.version {
            Version::V4 => {
                let mut builder = v4::ConnectPacket::builder(config.client_id.clone())
                    .keep_alive(config.keep_alive)
                    .clean_session(config.clean_session);
                if !config.username.is_empty() {
                    builder = builder.username(config.username.clone());
                }
                if !config.password.is_empty() {
                    builder = builder.password(Bytes::from(config.password.clone()));
                }
                Outgoing::V4(v4::Packet::Connect(builder.build()))
            }
            Version::V5 => {
                let mut builder = v5::ConnectPacket::builder(config.client_id.clone())
                    .keep_alive(config.keep_alive)
                    .clean_start(config.clean_session);
                if !config.username.is_empty() {
                    builder = builder.username(config.username.clone());
                }
                if !config.password.is_empty() {
                    builder = builder.password(Bytes::from(config.password.clone()));
                }
                Outgoing::v5(v5::Packet::Connect(builder.build()))
            }
        };
        self.write_packet(packet).await
    }

    pub(super) async fn send_subscribe(&mut self, topic: &str, qos: u8) -> AppResult<()> {
        let packet_id = self.ids.alloc();
        let packet = match self.version {
            Version::V4 => Outgoing::V4(v4::Packet::Subscribe(v4::SubscribePacket::new(
                packet_id,
                topic,
                packet_qos(qos)?,
            ))),
            Version::V5 => {
                let subscribe = v5::SubscribePacketBuilder::new(packet_id)
                    .topic(topic, packet_qos(qos)?)
                    .build()
                    .ok_or_else(|| AppError::Validation("subscribe needs a topic filter".into()))?;
                Outgoing::v5(v5::Packet::Subscribe(subscribe))
            }
        };
        self.write_packet(packet).await?;
        self.pending_sub.insert(packet_id, topic.to_string());
        Ok(())
    }

    pub(super) async fn send_unsubscribe(&mut self, topic: &str) -> AppResult<()> {
        let packet_id = self.ids.alloc();
        let packet = match self.version {
            Version::V4 => Outgoing::V4(v4::Packet::Unsubscribe(v4::UnsubscribePacket::new(
                packet_id, topic,
            ))),
            Version::V5 => Outgoing::v5(v5::Packet::Unsubscribe(v5::UnsubscribePacket {
                packet_id,
                properties: v5::Properties::new(),
                topics: vec![topic.to_string()],
            })),
        };
        self.write_packet(packet).await
    }

    pub(super) async fn send_publish(
        &mut self,
        id: &str,
        sink: &MqttSink,
        topic: &str,
        payload: Vec<u8>,
        qos: u8,
        retain: bool,
    ) -> AppResult<()> {
        let packet_id = if qos == 0 {
            None
        } else {
            Some(self.ids.alloc())
        };
        let payload = Bytes::from(payload);
        let packet = match self.version {
            Version::V4 => {
                let mut builder = v4::PublishPacketBuilder::new(topic, payload.clone())
                    .qos(packet_qos(qos)?)
                    .retain(retain);
                if let Some(packet_id) = packet_id {
                    builder = builder.packet_id(packet_id);
                }
                Outgoing::V4(v4::Packet::Publish(builder.build()))
            }
            Version::V5 => {
                let mut builder = v5::PublishPacketBuilder::new(topic, payload.clone())
                    .qos(packet_qos(qos)?)
                    .retain(retain);
                if let Some(packet_id) = packet_id {
                    builder = builder.packet_id(packet_id);
                }
                Outgoing::v5(v5::Packet::Publish(builder.build()))
            }
        };
        self.write_packet(packet).await?;
        emit_message(sink, id, "out", topic, &payload, qos, retain);
        Ok(())
    }

    pub(super) async fn send_ping(&mut self) -> AppResult<()> {
        let packet = match self.version {
            Version::V4 => Outgoing::V4(v4::Packet::PingReq(v4::PingReqPacket)),
            Version::V5 => Outgoing::v5(v5::Packet::PingReq(v5::PingReqPacket)),
        };
        self.write_packet(packet).await
    }

    pub(super) async fn send_disconnect(&mut self) -> AppResult<()> {
        let packet = match self.version {
            Version::V4 => Outgoing::V4(v4::Packet::Disconnect(v4::DisconnectPacket)),
            Version::V5 => Outgoing::v5(v5::Packet::Disconnect(v5::DisconnectPacket::default())),
        };
        self.write_packet(packet).await
    }
}

fn puback(version: Version, packet_id: u16) -> Outgoing {
    match version {
        Version::V4 => Outgoing::V4(v4::Packet::PubAck(v4::PubAckPacket { packet_id })),
        Version::V5 => Outgoing::v5(v5::Packet::PubAck(v5::PubAckPacket {
            packet_id,
            reason_code: v5::ReasonCode::Success,
            properties: v5::Properties::new(),
        })),
    }
}

fn pubrec(version: Version, packet_id: u16) -> Outgoing {
    match version {
        Version::V4 => Outgoing::V4(v4::Packet::PubRec(v4::PubRecPacket { packet_id })),
        Version::V5 => Outgoing::v5(v5::Packet::PubRec(v5::PubRecPacket {
            packet_id,
            reason_code: v5::ReasonCode::Success,
            properties: v5::Properties::new(),
        })),
    }
}

fn pubrel(version: Version, packet_id: u16) -> Outgoing {
    match version {
        Version::V4 => Outgoing::V4(v4::Packet::PubRel(v4::PubRelPacket { packet_id })),
        Version::V5 => Outgoing::v5(v5::Packet::PubRel(v5::PubRelPacket {
            packet_id,
            reason_code: v5::ReasonCode::Success,
            properties: v5::Properties::new(),
        })),
    }
}

fn pubcomp(version: Version, packet_id: u16) -> Outgoing {
    match version {
        Version::V4 => Outgoing::V4(v4::Packet::PubComp(v4::PubCompPacket { packet_id })),
        Version::V5 => Outgoing::v5(v5::Packet::PubComp(v5::PubCompPacket {
            packet_id,
            reason_code: v5::ReasonCode::Success,
            properties: v5::Properties::new(),
        })),
    }
}

fn encode(version: Version, max_packet: u32, packet: Outgoing) -> AppResult<BytesMut> {
    let mut dst = BytesMut::new();
    match (version, packet) {
        (Version::V4, Outgoing::V4(packet)) => {
            let mut codec = v4::MqttCodec::new();
            codec.encode(packet, &mut dst).map_err(codec_error)?;
        }
        (Version::V5, Outgoing::V5(packet)) => {
            let mut codec = v5_codec(max_packet);
            codec.encode(*packet, &mut dst).map_err(codec_error)?;
        }
        _ => {
            return Err(AppError::Internal(
                "mqtt packet version does not match the session".into(),
            ));
        }
    }
    Ok(dst)
}

fn packet_qos<T: TryFrom<u8, Error = &'static str>>(qos: u8) -> AppResult<T> {
    T::try_from(qos).map_err(|error| AppError::Validation(error.into()))
}

fn codec_error(error: mqtt_codec::MqttError) -> AppError {
    AppError::Validation(error.to_string())
}
