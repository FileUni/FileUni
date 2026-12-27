use rumqttc::{AsyncClient, Event, Incoming, MqttOptions, QoS, Transport};
use std::time::{SystemTime, UNIX_EPOCH};

fn test_topic() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("fileuni/chat/test/{}", now)
}

fn test_client_id(prefix: &str) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("{}-{}", prefix, now)
}

async fn wait_for_connack(eventloop: &mut rumqttc::EventLoop) {
    let started = std::time::Instant::now();
    while started.elapsed() < std::time::Duration::from_secs(10) {
        if let Ok(Event::Incoming(Incoming::ConnAck(_))) = eventloop.poll().await {
            return;
        }
    }
    panic!("connection was not acknowledged in time");
}

async fn wait_for_suback(eventloop: &mut rumqttc::EventLoop) {
    let started = std::time::Instant::now();
    while started.elapsed() < std::time::Duration::from_secs(10) {
        if let Ok(Event::Incoming(Incoming::SubAck(_))) = eventloop.poll().await {
            return;
        }
    }
    panic!("subscription was not acknowledged in time");
}

async fn wait_for_payload(
    eventloop: &mut rumqttc::EventLoop,
    topic: &str,
    expected: &[u8],
) -> bool {
    let started = std::time::Instant::now();
    while started.elapsed() < std::time::Duration::from_secs(10) {
        if let Ok(Event::Incoming(Incoming::Publish(packet))) = eventloop.poll().await
            && packet.topic == topic
            && packet.payload.as_ref() == expected
        {
            return true;
        }
    }
    false
}

#[tokio::test]
async fn external_mqtt_tcp_smoke() {
    if std::env::var("FILEUNI_CHAT_RUN_EXTERNAL_MQTT_TESTS").ok().as_deref() != Some("1") {
        return;
    }
    let topic = test_topic();
    let subscriber_options = MqttOptions::new(test_client_id("fileuni-chat-sub-tcp"), "test.mosquitto.org", 1883);
    let publisher_options = MqttOptions::new(test_client_id("fileuni-chat-pub-tcp"), "test.mosquitto.org", 1883);
    let (subscriber, mut subscriber_loop) = AsyncClient::new(subscriber_options, 10);
    let (publisher, mut publisher_loop) = AsyncClient::new(publisher_options, 10);

    wait_for_connack(&mut subscriber_loop).await;
    subscriber.subscribe(&topic, QoS::AtLeastOnce).await.expect("subscribe tcp");
    wait_for_suback(&mut subscriber_loop).await;

    let publisher_poll = tokio::spawn(async move {
        let started = std::time::Instant::now();
        while started.elapsed() < std::time::Duration::from_secs(5) {
            let _ = publisher_loop.poll().await;
        }
    });

    publisher.publish(&topic, QoS::AtLeastOnce, false, b"hello-tcp".to_vec()).await.expect("publish tcp");
    let got = wait_for_payload(&mut subscriber_loop, &topic, b"hello-tcp").await;
    publisher_poll.abort();
    assert!(got, "did not receive mqtt publish back from tcp test broker");
}

#[tokio::test]
async fn external_mqtt_tls_smoke() {
    if std::env::var("FILEUNI_CHAT_RUN_EXTERNAL_MQTT_TESTS").ok().as_deref() != Some("1") {
        return;
    }
    let topic = test_topic();
    let mut subscriber_options = MqttOptions::new(test_client_id("fileuni-chat-sub-tls"), "test.mosquitto.org", 8886);
    subscriber_options.set_transport(Transport::tls_with_default_config());
    let mut publisher_options = MqttOptions::new(test_client_id("fileuni-chat-pub-tls"), "test.mosquitto.org", 8886);
    publisher_options.set_transport(Transport::tls_with_default_config());
    let (subscriber, mut subscriber_loop) = AsyncClient::new(subscriber_options, 10);
    let (publisher, mut publisher_loop) = AsyncClient::new(publisher_options, 10);

    wait_for_connack(&mut subscriber_loop).await;
    subscriber.subscribe(&topic, QoS::AtLeastOnce).await.expect("subscribe tls");
    wait_for_suback(&mut subscriber_loop).await;

    let publisher_poll = tokio::spawn(async move {
        let started = std::time::Instant::now();
        while started.elapsed() < std::time::Duration::from_secs(5) {
            let _ = publisher_loop.poll().await;
        }
    });

    publisher.publish(&topic, QoS::AtLeastOnce, false, b"hello-tls".to_vec()).await.expect("publish tls");
    let got = wait_for_payload(&mut subscriber_loop, &topic, b"hello-tls").await;
    publisher_poll.abort();
    assert!(got, "did not receive mqtt publish back from tls test broker");
}
