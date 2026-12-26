use super::transport::TEST_ROOT;
use super::*;
use futures_util::{SinkExt, StreamExt};
use mqtt_codec::{Decoder, Encoder};
use std::sync::Mutex as StdMutex;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;

#[test]
fn rejects_password_without_username() {
    let registry = Arc::new(MqttRegistry::new());
    let error = registry
        .connect(sample_connect("mqtt://127.0.0.1:1", 4), sink_pair().0)
        .expect_err("password without username");
    assert!(error.to_string().contains("username"));
}

#[tokio::test]
async fn dropping_registry_aborts_a_pending_connection() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut config = sample_connect(&format!("mqtt://{}", listener.local_addr().unwrap()), 4);
    config.password.clear();
    let registry = Arc::new(MqttRegistry::new());
    let weak = Arc::downgrade(&registry);
    registry.connect(config, sink_pair().0).unwrap();
    let (mut stream, _) = listener.accept().await.unwrap();
    drop(registry);
    assert!(weak.upgrade().is_none());
    let mut data = Vec::new();
    tokio::time::timeout(Duration::from_secs(2), stream.read_to_end(&mut data))
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn v4_tcp_publish_is_delivered_back() {
    let (address, task) = spawn_v4_tcp().await;
    round_trip(&format!("mqtt://{address}"), 4, false).await;
    task.abort();
}

#[tokio::test]
async fn v5_tcp_publish_is_delivered_back() {
    let (address, task) = spawn_v5_tcp().await;
    round_trip(&format!("mqtt://{address}"), 5, false).await;
    task.abort();
}

#[tokio::test]
async fn v4_websocket_publish_is_delivered_back() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let socket = tokio_tungstenite::accept_hdr_async(
            stream,
            |request: &http::Request<()>, mut response: http::Response<()>| {
                if let Some(protocol) = request.headers().get(http::header::SEC_WEBSOCKET_PROTOCOL)
                {
                    response
                        .headers_mut()
                        .insert(http::header::SEC_WEBSOCKET_PROTOCOL, protocol.clone());
                }
                Ok::<_, http::Response<Option<String>>>(response)
            },
        )
        .await
        .unwrap();
        drive_v4_ws(socket).await;
    });
    round_trip(&format!("ws://{address}/mqtt"), 4, false).await;
    task.abort();
}

#[tokio::test]
async fn v4_tls_publish_is_delivered_back() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (config, cert) = zerda_net::test_server_tls();
    TEST_ROOT.set(cert).unwrap();
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
    let task = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let stream = acceptor.accept(stream).await.unwrap();
        drive_v4_byte(stream).await;
    });
    round_trip(&format!("mqtts://{address}"), 4, true).await;
    task.abort();
}

async fn round_trip(url: &str, level: u8, tls: bool) {
    let (sink, messages, statuses) = sink_pair();
    let registry = Arc::new(MqttRegistry::new());
    let mut config = sample_connect(url, level);
    config.password.clear();
    config.tls = tls;
    config.subscriptions = vec![("sensors/temp".into(), 1)];
    let id = registry.connect(config, sink).unwrap();
    wait_status(&statuses, "subscribed").await;
    registry
        .publish(&id, "sensors/temp", b"21".to_vec(), 1, false)
        .unwrap();
    let incoming = wait_payload(&messages, "21").await;
    assert_eq!(incoming.topic, "sensors/temp");
    assert_eq!(incoming.qos, 0);
    registry
        .publish(&id, "sensors/temp", b"22".to_vec(), 2, false)
        .unwrap();
    let exactly_once = wait_payload(&messages, "22").await;
    assert_eq!(exactly_once.topic, "sensors/temp");
    assert_eq!(exactly_once.qos, 0);
    registry.disconnect(&id);
    wait_status(&statuses, "closed").await;
}

fn sample_connect(url: &str, level: u8) -> MqttConnect {
    MqttConnect {
        broker_url: url.to_string(),
        tls: false,
        client_id: "zerda-test".into(),
        username: String::new(),
        password: "secret".into(),
        keep_alive: 30,
        clean_session: true,
        protocol_level: level,
        subscriptions: Vec::new(),
    }
}

fn sink_pair() -> CapturedEvents {
    let messages = Arc::new(StdMutex::new(Vec::new()));
    let statuses = Arc::new(StdMutex::new(Vec::new()));
    let messages_sink = Arc::clone(&messages);
    let statuses_sink = Arc::clone(&statuses);
    let sink = MqttSink::new(
        move |event| messages_sink.lock().unwrap().push(event),
        move |event| statuses_sink.lock().unwrap().push(event),
    );
    (sink, messages, statuses)
}

type CapturedEvents = (
    MqttSink,
    Arc<StdMutex<Vec<MqttMessageEvent>>>,
    Arc<StdMutex<Vec<MqttStatusEvent>>>,
);

async fn wait_status(statuses: &StdMutex<Vec<MqttStatusEvent>>, kind: &str) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        if statuses
            .lock()
            .unwrap()
            .iter()
            .any(|event| event.status == kind)
        {
            return;
        }
        if tokio::time::Instant::now() > deadline {
            panic!(
                "timed out waiting for {kind}: {:?}",
                statuses.lock().unwrap()
            );
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn wait_payload(
    messages: &StdMutex<Vec<MqttMessageEvent>>,
    payload: &str,
) -> MqttMessageEvent {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(event) = messages
            .lock()
            .unwrap()
            .iter()
            .find(|event| event.direction == "in" && event.payload == payload)
            .cloned()
        {
            return event;
        }
        if tokio::time::Instant::now() > deadline {
            panic!(
                "timed out waiting for publish: {:?}",
                messages.lock().unwrap()
            );
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn spawn_v4_tcp() -> (std::net::SocketAddr, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        drive_v4_byte(stream).await;
    });
    (address, task)
}

async fn spawn_v5_tcp() -> (std::net::SocketAddr, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        drive_v5_byte(stream).await;
    });
    (address, task)
}

async fn drive_v4_byte<S>(mut stream: S)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut codec = mqtt_codec::v4::MqttCodec::new();
    let mut buf = BytesMut::new();
    let mut subs = Vec::new();
    let mut held = HashMap::new();
    loop {
        let packet = read_codec(&mut stream, &mut codec, &mut buf).await;
        let reply = respond_v4(packet, &mut subs, &mut held);
        for packet in reply.packets {
            write_codec(&mut stream, &mut codec, packet).await;
        }
        if reply.close {
            break;
        }
    }
}

async fn drive_v4_ws(socket: tokio_tungstenite::WebSocketStream<TcpStream>) {
    let (mut write, mut read) = socket.split();
    let mut codec = mqtt_codec::v4::MqttCodec::new();
    let mut buf = BytesMut::new();
    let mut subs = Vec::new();
    let mut held = HashMap::new();
    loop {
        let message = read.next().await.unwrap().unwrap();
        let tokio_tungstenite::tungstenite::Message::Binary(bytes) = message else {
            continue;
        };
        buf.extend_from_slice(&bytes);
        while let Some(packet) = codec.decode(&mut buf).unwrap() {
            let reply = respond_v4(packet, &mut subs, &mut held);
            for packet in reply.packets {
                let mut dst = BytesMut::new();
                codec.encode(packet, &mut dst).unwrap();
                write
                    .send(tokio_tungstenite::tungstenite::Message::Binary(
                        dst.to_vec().into(),
                    ))
                    .await
                    .unwrap();
            }
            if reply.close {
                return;
            }
        }
    }
}

async fn drive_v5_byte<S>(mut stream: S)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut codec = mqtt_codec::v5::MqttCodec::new();
    let mut buf = BytesMut::new();
    let mut subs = Vec::new();
    let mut held = HashMap::new();
    loop {
        let packet = read_codec(&mut stream, &mut codec, &mut buf).await;
        let reply = respond_v5(packet, &mut subs, &mut held);
        for packet in reply.packets {
            write_codec(&mut stream, &mut codec, packet).await;
        }
        if reply.close {
            break;
        }
    }
}

async fn read_codec<S, C>(stream: &mut S, codec: &mut C, buf: &mut BytesMut) -> C::Item
where
    S: AsyncRead + Unpin,
    C: Decoder,
    C::Error: std::fmt::Debug,
{
    loop {
        if let Some(packet) = codec.decode(buf).unwrap() {
            return packet;
        }
        let n = stream.read_buf(buf).await.unwrap();
        assert!(n > 0, "broker connection closed");
    }
}

async fn write_codec<S, C, I>(stream: &mut S, codec: &mut C, packet: I)
where
    S: AsyncWrite + Unpin,
    C: Encoder<I>,
    <C as Encoder<I>>::Error: std::fmt::Debug,
{
    let mut dst = BytesMut::new();
    codec.encode(packet, &mut dst).unwrap();
    stream.write_all(&dst).await.unwrap();
    stream.flush().await.unwrap();
}

struct Reply<P> {
    packets: Vec<P>,
    close: bool,
}

fn respond_v4(
    packet: mqtt_codec::v4::Packet,
    subs: &mut Vec<String>,
    held: &mut HashMap<u16, mqtt_codec::v4::PublishPacket>,
) -> Reply<mqtt_codec::v4::Packet> {
    use mqtt_codec::v4::{
        ConnAckPacket, Packet, PubAckPacket, PubCompPacket, PubRecPacket, PublishPacket,
        SubAckPacket, SubAckReturnCode, UnsubAckPacket,
    };
    match packet {
        Packet::Connect(_) => Reply {
            packets: vec![Packet::ConnAck(ConnAckPacket::accepted(false))],
            close: false,
        },
        Packet::Subscribe(subscribe) => {
            let packet_id = subscribe.packet_id;
            let codes = subscribe
                .topics
                .iter()
                .map(|(_, qos)| match qos {
                    mqtt_codec::v4::QoS::AtMostOnce => SubAckReturnCode::SuccessQoS0,
                    mqtt_codec::v4::QoS::AtLeastOnce => SubAckReturnCode::SuccessQoS1,
                    mqtt_codec::v4::QoS::ExactlyOnce => SubAckReturnCode::SuccessQoS2,
                })
                .collect();
            subs.extend(subscribe.topics.into_iter().map(|(topic, _)| topic));
            Reply {
                packets: vec![Packet::SubAck(SubAckPacket::new(packet_id, codes))],
                close: false,
            }
        }
        Packet::Unsubscribe(unsubscribe) => {
            let packet_id = unsubscribe.packet_id;
            subs.retain(|topic| !unsubscribe.topics.contains(topic));
            Reply {
                packets: vec![Packet::UnsubAck(UnsubAckPacket { packet_id })],
                close: false,
            }
        }
        Packet::Publish(publish) => {
            let mut packets = Vec::new();
            if let Some(packet_id) = publish.packet_id {
                match publish.qos {
                    mqtt_codec::v4::QoS::AtLeastOnce => {
                        packets.push(Packet::PubAck(PubAckPacket { packet_id }));
                    }
                    mqtt_codec::v4::QoS::ExactlyOnce => {
                        packets.push(Packet::PubRec(PubRecPacket { packet_id }));
                        held.insert(packet_id, publish);
                        return Reply {
                            packets,
                            close: false,
                        };
                    }
                    mqtt_codec::v4::QoS::AtMostOnce => {}
                }
            }
            if subs
                .iter()
                .any(|filter| topic_matches(filter, &publish.topic_name))
            {
                packets.push(Packet::Publish(PublishPacket::new(
                    publish.topic_name,
                    publish.payload,
                )));
            }
            Reply {
                packets,
                close: false,
            }
        }
        Packet::PubRel(rel) => {
            let mut packets = Vec::new();
            if let Some(publish) = held.remove(&rel.packet_id) {
                packets.push(Packet::Publish(PublishPacket::new(
                    publish.topic_name,
                    publish.payload,
                )));
            }
            packets.push(Packet::PubComp(PubCompPacket {
                packet_id: rel.packet_id,
            }));
            Reply {
                packets,
                close: false,
            }
        }
        Packet::PingReq(_) => Reply {
            packets: vec![Packet::PingResp(mqtt_codec::v4::PingRespPacket)],
            close: false,
        },
        Packet::Disconnect(_) => Reply {
            packets: Vec::new(),
            close: true,
        },
        _ => Reply {
            packets: Vec::new(),
            close: false,
        },
    }
}

fn respond_v5(
    packet: mqtt_codec::v5::Packet,
    subs: &mut Vec<String>,
    held: &mut HashMap<u16, mqtt_codec::v5::PublishPacket>,
) -> Reply<mqtt_codec::v5::Packet> {
    use mqtt_codec::v5::{
        ConnAckPacket, Packet, Properties, PubAckPacket, PubCompPacket, PubRecPacket,
        PublishPacket, QoS, ReasonCode, SubAckPacket, UnsubAckPacket,
    };
    let props = Properties::new;
    match packet {
        Packet::Connect(_) => Reply {
            packets: vec![Packet::ConnAck(ConnAckPacket::accepted(false))],
            close: false,
        },
        Packet::Subscribe(subscribe) => {
            let packet_id = subscribe.packet_id;
            let reason_codes = subscribe
                .topics
                .iter()
                .map(|topic| match topic.qos {
                    QoS::AtMostOnce => ReasonCode::Success,
                    QoS::AtLeastOnce => ReasonCode::GrantedQoS1,
                    QoS::ExactlyOnce => ReasonCode::GrantedQoS2,
                })
                .collect();
            subs.extend(subscribe.topics.into_iter().map(|topic| topic.topic_filter));
            Reply {
                packets: vec![Packet::SubAck(SubAckPacket {
                    packet_id,
                    properties: props(),
                    reason_codes,
                })],
                close: false,
            }
        }
        Packet::Unsubscribe(unsubscribe) => {
            let packet_id = unsubscribe.packet_id;
            let reason_codes = vec![ReasonCode::Success; unsubscribe.topics.len()];
            subs.retain(|topic| !unsubscribe.topics.contains(topic));
            Reply {
                packets: vec![Packet::UnsubAck(UnsubAckPacket {
                    packet_id,
                    properties: props(),
                    reason_codes,
                })],
                close: false,
            }
        }
        Packet::Publish(publish) => {
            let mut packets = Vec::new();
            if let Some(packet_id) = publish.packet_id {
                match publish.qos {
                    QoS::AtLeastOnce => packets.push(Packet::PubAck(PubAckPacket {
                        packet_id,
                        reason_code: ReasonCode::Success,
                        properties: props(),
                    })),
                    QoS::ExactlyOnce => {
                        packets.push(Packet::PubRec(PubRecPacket {
                            packet_id,
                            reason_code: ReasonCode::Success,
                            properties: props(),
                        }));
                        held.insert(packet_id, publish);
                        return Reply {
                            packets,
                            close: false,
                        };
                    }
                    QoS::AtMostOnce => {}
                }
            }
            if subs
                .iter()
                .any(|filter| topic_matches(filter, &publish.topic_name))
            {
                packets.push(Packet::Publish(PublishPacket::new(
                    publish.topic_name,
                    publish.payload,
                )));
            }
            Reply {
                packets,
                close: false,
            }
        }
        Packet::PubRel(rel) => {
            let mut packets = Vec::new();
            if let Some(publish) = held.remove(&rel.packet_id) {
                packets.push(Packet::Publish(PublishPacket::new(
                    publish.topic_name,
                    publish.payload,
                )));
            }
            packets.push(Packet::PubComp(PubCompPacket {
                packet_id: rel.packet_id,
                reason_code: ReasonCode::Success,
                properties: props(),
            }));
            Reply {
                packets,
                close: false,
            }
        }
        Packet::PingReq(_) => Reply {
            packets: vec![Packet::PingResp(mqtt_codec::v5::PingRespPacket)],
            close: false,
        },
        Packet::Disconnect(_) => Reply {
            packets: Vec::new(),
            close: true,
        },
        _ => Reply {
            packets: Vec::new(),
            close: false,
        },
    }
}

fn topic_matches(filter: &str, topic: &str) -> bool {
    let filter_levels: Vec<&str> = filter.split('/').collect();
    let topic_levels: Vec<&str> = topic.split('/').collect();
    let mut topic_index = 0;
    for (filter_index, level) in filter_levels.iter().enumerate() {
        if *level == "#" {
            return filter_index + 1 == filter_levels.len();
        }
        if topic_index >= topic_levels.len() {
            return false;
        }
        if *level != "+" && *level != topic_levels[topic_index] {
            return false;
        }
        topic_index += 1;
    }
    topic_index == topic_levels.len()
}
