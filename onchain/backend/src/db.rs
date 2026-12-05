//! SQLite storage: raw readings (with their SHA-256 leaf hash) and anchored batches.
use std::path::Path;

use rusqlite::Connection;

pub fn open(path: &Path) -> anyhow::Result<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let c = Connection::open(path)?;
    c.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA busy_timeout=5000;
         CREATE TABLE IF NOT EXISTS readings (
           id            INTEGER PRIMARY KEY,
           device_id     TEXT    NOT NULL,
           event         TEXT    NOT NULL,
           ts            INTEGER NOT NULL,   -- unix seconds (device clock, or server if unsynced)
           ts_source     TEXT    NOT NULL,   -- 'device' | 'server'
           received_at   INTEGER NOT NULL,   -- unix ms, server clock
           raw           BLOB    NOT NULL,   -- exact MQTT payload bytes
           leaf_hash     BLOB    NOT NULL,   -- sha256(raw), the Merkle leaf
           voltage_v REAL, current_a REAL, power_w REAL, energy_kwh REAL, frequency_hz REAL, pf REAL,
           status        TEXT    NOT NULL,   -- 'pending' | 'batched' | 'event' | 'rejected'
           reject_reason TEXT,
           batch_id      INTEGER,
           leaf_index    INTEGER
         );
         CREATE INDEX IF NOT EXISTS readings_by_status ON readings(device_id, status, ts);
         CREATE INDEX IF NOT EXISTS readings_by_batch ON readings(batch_id, leaf_index);
         CREATE TABLE IF NOT EXISTS batches (
           id            INTEGER PRIMARY KEY,
           device_id     TEXT    NOT NULL,
           chain_index   INTEGER NOT NULL,   -- index of the Batch PDA on-chain
           start_ts      INTEGER NOT NULL,
           end_ts        INTEGER NOT NULL,
           energy_mwh    INTEGER NOT NULL,   -- integrated from power_w (what goes on-chain)
           counter_mwh   INTEGER NOT NULL,   -- from the PZEM energy counter (cross-check)
           reading_count INTEGER NOT NULL,
           merkle_root   BLOB    NOT NULL,
           batch_pda     TEXT    NOT NULL,
           tx_sig        TEXT    NOT NULL,
           cluster       TEXT    NOT NULL,
           anchored_at   INTEGER NOT NULL,
           ef_month       TEXT,              -- month of the emission factor used ('YYYY-MM')
           ef_cm          REAL,              -- combined-margin factor used, tCO2/MWh
           ef_provisional INTEGER,           -- 1 = month not published or placeholder value
           ef_source      TEXT
         );
         CREATE TABLE IF NOT EXISTS emission_factors (
           month  TEXT PRIMARY KEY,          -- 'YYYY-MM'
           om     REAL NOT NULL,             -- operating margin, tCO2/MWh (MCTI, monthly)
           bm     REAL NOT NULL,             -- build margin, tCO2/MWh (MCTI, yearly)
           status TEXT NOT NULL,             -- 'official' | 'placeholder'
           source TEXT NOT NULL
         );",
    )?;
    // Databases created before the emission factor columns existed.
    for (col, ty) in [("ef_month", "TEXT"), ("ef_cm", "REAL"), ("ef_provisional", "INTEGER"), ("ef_source", "TEXT")] {
        let exists: bool = c.query_row(
            "SELECT COUNT(*) > 0 FROM pragma_table_info('batches') WHERE name = ?1",
            [col],
            |r| r.get(0),
        )?;
        if !exists {
            c.execute_batch(&format!("ALTER TABLE batches ADD COLUMN {col} {ty}"))?;
        }
    }
    Ok(c)
}
