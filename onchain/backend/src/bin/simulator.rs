//! Publishes readings shaped exactly like the ESP32 + PZEM-004T firmware, so the
//! pipeline can be tested (and demoed) without the meter.
//!
//!   cargo run -p sun-backend --bin simulator -- --device esp32-sim-01
use std::{thread, time::Duration};

use clap::Parser;
use rand::Rng;
use rumqttc::{Client, MqttOptions, QoS};
use serde_json::json;

#[derive(Parser)]
#[command(about = "Fake PZEM-004T meter publishing to MQTT")]
struct Args {
    #[arg(long, env = "MQTT_HOST", default_value = "172.20.10.3")]
    host: String,
    #[arg(long, env = "MQTT_PORT", default_value_t = 1883)]
    port: u16,
    #[arg(long, env = "MQTT_TOPIC", default_value = "pzem/dados")]
    topic: String,
    /// Use an id different from the real meter, or the two streams get mixed
    #[arg(long, default_value = "esp32-sim-01")]
    device: String,
    /// Seconds between readings (the firmware uses 2)
    #[arg(long, default_value_t = 2.0)]
    interval: f64,
    /// Average power in watts
    #[arg(long, default_value_t = 450.0)]
    watts: f64,
}

fn now_iso() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

fn main() -> anyhow::Result<()> {
    let a = Args::parse();
    let mut opts = MqttOptions::new(format!("{}-{}", a.device, std::process::id()), &a.host, a.port);
    opts.set_keep_alive(Duration::from_secs(30));
    let (client, mut conn) = Client::new(opts, 50);
    thread::spawn(move || {
        for ev in conn.iter() {
            if let Err(e) = ev {
                eprintln!("mqtt: {e}");
                thread::sleep(Duration::from_secs(2));
            }
        }
    });

    let send = |v: serde_json::Value| {
        let s = v.to_string();
        match client.publish(&a.topic, QoS::AtMostOnce, false, s.clone()) {
            Ok(_) => println!("{s}"),
            Err(e) => eprintln!("publish failed: {e}"),
        }
    };

    send(json!({"device_id": a.device, "timestamp": now_iso(), "event": "connected"}));
    let mut rng = rand::thread_rng();
    let mut power = a.watts;
    let mut energy_kwh = 0.0_f64;
    loop {
        thread::sleep(Duration::from_secs_f64(a.interval));
        // Slow random walk around the target power, like clouds over a panel.
        power = (power + rng.gen_range(-0.08..0.08) * a.watts).clamp(a.watts * 0.3, a.watts * 1.5);
        energy_kwh += power * a.interval / 3_600_000.0;
        let voltage: f64 = 127.0 + rng.gen_range(-2.0..2.0);
        let pf: f64 = rng.gen_range(0.90..0.99);
        let current = power / (voltage * pf);
        send(json!({
            "device_id": a.device,
            "timestamp": now_iso(),
            "event": "telemetry",
            "voltage_v": (voltage * 10.0).round() / 10.0,
            "current_a": (current * 1000.0).round() / 1000.0,
            "power_w": (power * 10.0).round() / 10.0,
            "energy_kwh": (energy_kwh * 1000.0).round() / 1000.0,
            "frequency_hz": 60.0,
            "pf": (pf * 100.0).round() / 100.0,
        }));
    }
}
