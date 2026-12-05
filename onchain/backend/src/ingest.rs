//! MQTT subscriber: validates each payload and stores the exact bytes + SHA-256.
use std::{thread, time::Duration};

use rs_merkle::{algorithms::Sha256, Hasher};
use rumqttc::{Client, Event, MqttOptions, Packet, QoS};
use rusqlite::{params, Connection};
use serde_json::Value;

use crate::{now_ms, Config};

/// Readings whose device clock is further than this from the server clock use
/// the server time instead (also covers the firmware's "unsynced" timestamp).
const MAX_CLOCK_SKEW_S: i64 = 300;

pub fn run(cfg: Config) -> anyhow::Result<()> {
    let db = crate::db::open(&cfg.db)?;
    let mut opts = MqttOptions::new(format!("sun-backend-{}", std::process::id()), &cfg.mqtt_host, cfg.mqtt_port);
    opts.set_keep_alive(Duration::from_secs(30));
    opts.set_max_packet_size(16 * 1024, 16 * 1024);
    let (client, mut conn) = Client::new(opts, 100);
    println!("[mqtt] connecting to {}:{} topic {}", cfg.mqtt_host, cfg.mqtt_port, cfg.mqtt_topic);

    for ev in conn.iter() {
        match ev {
            Ok(Event::Incoming(Packet::ConnAck(_))) => {
                println!("[mqtt] connected, subscribing to {}", cfg.mqtt_topic);
                // Subscribe on every (re)connect: the session is not persistent.
                if let Err(e) = client.try_subscribe(&cfg.mqtt_topic, QoS::AtMostOnce) {
                    eprintln!("[mqtt] subscribe failed: {e}");
                }
            }
            Ok(Event::Incoming(Packet::Publish(p))) => {
                if let Err(e) = store(&db, &p.payload) {
                    eprintln!("[ingest] dropped payload: {e} :: {}", String::from_utf8_lossy(&p.payload));
                }
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("[mqtt] {e}; retrying in 3s");
                thread::sleep(Duration::from_secs(3));
            }
        }
    }
    Ok(())
}

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

/// Returns why a telemetry reading is implausible, if it is.
fn check_ranges(v: &Value) -> Option<String> {
    let rules: [(&str, f64, f64); 6] = [
        ("voltage_v", 0.0, 300.0),
        ("current_a", 0.0, 100.0),
        ("power_w", 0.0, 25_000.0),
        ("energy_kwh", 0.0, 10_000.0),
        ("frequency_hz", 40.0, 70.0),
        ("pf", 0.0, 1.0),
    ];
    for (k, lo, hi) in rules {
        match num(v, k) {
            None => return Some(format!("missing {k}")),
            Some(x) if !(lo..=hi).contains(&x) => return Some(format!("{k}={x} outside {lo}..{hi}")),
            _ => {}
        }
    }
    None
}

fn store(db: &Connection, raw: &[u8]) -> anyhow::Result<()> {
    let v: Value = serde_json::from_slice(raw)?;
    let device = v.get("device_id").and_then(Value::as_str).unwrap_or_default();
    anyhow::ensure!(!device.is_empty() && device.len() <= 32, "device_id must have 1 to 32 bytes");
    let event = v.get("event").and_then(Value::as_str).unwrap_or("telemetry");

    let received_at = now_ms();
    let server_ts = received_at / 1000;
    let device_ts = v
        .get("timestamp")
        .and_then(Value::as_str)
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.timestamp())
        .filter(|t| (t - server_ts).abs() <= MAX_CLOCK_SKEW_S);
    let (ts, ts_source) = match device_ts {
        Some(t) => (t, "device"),
        None => (server_ts, "server"),
    };

    // Readings with values (telemetry, energy_reset) go into batches; the rest are status events.
    let has_values = num(&v, "power_w").is_some();
    let (status, reason) = if !has_values {
        ("event", None)
    } else {
        match check_ranges(&v) {
            Some(r) => ("rejected", Some(r)),
            None => ("pending", None),
        }
    };

    db.execute(
        "INSERT INTO readings (device_id, event, ts, ts_source, received_at, raw, leaf_hash,
           voltage_v, current_a, power_w, energy_kwh, frequency_hz, pf, status, reject_reason)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            device,
            event,
            ts,
            ts_source,
            received_at,
            raw,
            Sha256::hash(raw).to_vec(),
            num(&v, "voltage_v"),
            num(&v, "current_a"),
            num(&v, "power_w"),
            num(&v, "energy_kwh"),
            num(&v, "frequency_hz"),
            num(&v, "pf"),
            status,
            reason,
        ],
    )?;
    match (status, &reason) {
        ("rejected", Some(r)) => eprintln!("[ingest] {device} rejected: {r}"),
        ("event", _) => println!("[ingest] {device} event {event}"),
        _ => {}
    }
    Ok(())
}
