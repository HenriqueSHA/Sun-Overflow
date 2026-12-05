//! Prints every message published on the broker topic, straight from MQTT
//! (independent of the backend). Use it to check whether the ESP32 is publishing.
//!
//!   cargo run -p sun-backend --bin mqtt-tap
use std::{thread, time::Duration};

use clap::Parser;
use rumqttc::{Client, Event, MqttOptions, Packet, QoS};

#[derive(Parser)]
#[command(about = "Show raw MQTT messages from the meter topic")]
struct Args {
    #[arg(long, env = "MQTT_HOST", default_value = "127.0.0.1")]
    host: String,
    #[arg(long, env = "MQTT_PORT", default_value_t = 1883)]
    port: u16,
    #[arg(long, env = "MQTT_TOPIC", default_value = "pzem/dados")]
    topic: String,
}

fn main() {
    let a = Args::parse();
    let mut opts = MqttOptions::new(format!("mqtt-tap-{}", std::process::id()), &a.host, a.port);
    opts.set_keep_alive(Duration::from_secs(30));
    let (client, mut conn) = Client::new(opts, 50);
    println!("broker {}:{}  topic {}", a.host, a.port, a.topic);
    for ev in conn.iter() {
        match ev {
            Ok(Event::Incoming(Packet::ConnAck(_))) => {
                println!("[{}] conectado ao broker", chrono::Local::now().format("%H:%M:%S"));
                let _ = client.try_subscribe(&a.topic, QoS::AtMostOnce);
            }
            Ok(Event::Incoming(Packet::Publish(p))) => {
                println!("[{}] {}", chrono::Local::now().format("%H:%M:%S"), String::from_utf8_lossy(&p.payload));
            }
            Ok(_) => {}
            Err(e) => {
                println!("[{}] SEM CONEXAO COM O BROKER: {e}", chrono::Local::now().format("%H:%M:%S"));
                thread::sleep(Duration::from_secs(3));
            }
        }
    }
}
