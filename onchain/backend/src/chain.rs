//! Batcher + Solana client. Runs on a plain OS thread because the blocking
//! anchor-client owns its own Tokio runtime and must not run inside another one.
use std::{
    collections::HashSet,
    rc::Rc,
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::{Duration, Instant},
};

use anchor_client::{
    anchor_lang::system_program,
    solana_sdk::{
        commitment_config::CommitmentConfig,
        pubkey::Pubkey,
        signature::{read_keypair_file, Keypair, Signer},
    },
    Client, Cluster, Program,
};
use energy_registry::{accounts, instruction, Batch, Device};
use rs_merkle::{algorithms::Sha256, MerkleTree};
use rusqlite::{params, Connection};
use tokio::sync::oneshot;

use crate::{now_ms, Config};

type Prog = Program<Rc<Keypair>>;

/// Requests the API sends to the chain thread.
pub enum ChainReq {
    /// Reads the Merkle root stored in a Batch account.
    BatchRoot { device_id: String, index: u64, reply: oneshot::Sender<Result<[u8; 32], String>> },
}

/// Gaps longer than this (meter offline) are not integrated as if power stayed constant.
const MAX_GAP_S: f64 = 10.0;

pub fn registry_pda() -> Pubkey {
    Pubkey::find_program_address(&[b"registry"], &energy_registry::ID).0
}
pub fn device_pda(id: &str) -> Pubkey {
    Pubkey::find_program_address(&[b"device", id.as_bytes()], &energy_registry::ID).0
}
pub fn batch_pda(device: &Pubkey, i: u64) -> Pubkey {
    Pubkey::find_program_address(&[b"batch", device.as_ref(), &i.to_le_bytes()], &energy_registry::ID).0
}

pub fn cluster(s: &str) -> Cluster {
    match s {
        "localnet" | "l" => Cluster::Localnet,
        "devnet" | "d" => Cluster::Devnet,
        url => Cluster::Custom(url.to_string(), url.replace("http", "ws").replace(":8899", ":8900")),
    }
}

pub fn run(cfg: Config, rx: Receiver<ChainReq>) -> anyhow::Result<()> {
    let db = crate::db::open(&cfg.db)?;
    let key = read_keypair_file(&cfg.backend_key)
        .map_err(|e| anyhow::anyhow!("backend key {}: {e} (run `registry-admin setup`)", cfg.backend_key.display()))?;
    let payer = Rc::new(key);
    println!("[chain] attestor {}  cluster {}  batch every {}s", payer.pubkey(), cfg.cluster, cfg.batch_secs);
    let client = Client::new_with_options(cluster(&cfg.cluster), payer.clone(), CommitmentConfig::confirmed());
    let p = client.program(energy_registry::ID)?;

    let mut warned: HashSet<String> = HashSet::new();
    let period = Duration::from_secs(cfg.batch_secs);
    let mut next = Instant::now() + period;
    loop {
        match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(ChainReq::BatchRoot { device_id, index, reply }) => {
                let r = p
                    .account::<Batch>(batch_pda(&device_pda(&device_id), index))
                    .map(|b| b.merkle_root)
                    .map_err(|e| e.to_string());
                let _ = reply.send(r);
            }
            Err(RecvTimeoutError::Timeout) => {
                next = Instant::now() + period;
                if let Err(e) = tick(&p, &db, &cfg, &mut warned) {
                    eprintln!("[chain] batch round failed: {e}");
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

struct Row {
    id: i64,
    ts: i64,
    power_w: f64,
    energy_kwh: f64,
    leaf: [u8; 32],
}

fn tick(p: &Prog, db: &Connection, cfg: &Config, warned: &mut HashSet<String>) -> anyhow::Result<()> {
    let devices: Vec<String> = db
        .prepare("SELECT DISTINCT device_id FROM readings WHERE status = 'pending'")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for id in devices {
        let dpda = device_pda(&id);
        let dev: Device = match p.account(dpda) {
            Ok(d) => d,
            Err(e) => {
                if warned.insert(id.clone()) {
                    eprintln!(
                        "[chain] device {id} not available on-chain ({e}). Register it with: \
                         cargo run -p registry-admin -- register-device {id}"
                    );
                }
                continue;
            }
        };
        warned.remove(&id);
        if let Err(e) = anchor_device(p, db, cfg, &id, &dpda, &dev) {
            eprintln!("[chain] {id}: {e}");
        }
    }
    Ok(())
}

fn anchor_device(p: &Prog, db: &Connection, cfg: &Config, id: &str, dpda: &Pubkey, dev: &Device) -> anyhow::Result<()> {
    // Anything older than the last anchored period can never be anchored (the program refuses overlaps).
    let stale = db.execute(
        "UPDATE readings SET status = 'rejected', reject_reason = 'before last anchored batch'
         WHERE device_id = ?1 AND status = 'pending' AND ts < ?2",
        params![id, dev.last_end_ts],
    )?;
    if stale > 0 {
        eprintln!("[chain] {id}: {stale} late readings rejected");
    }

    let rows: Vec<Row> = db
        .prepare(
            "SELECT id, ts, power_w, energy_kwh, leaf_hash FROM readings
             WHERE device_id = ?1 AND status = 'pending' ORDER BY ts, id",
        )?
        .query_map([id], |r| {
            let leaf: Vec<u8> = r.get(4)?;
            Ok(Row {
                id: r.get(0)?,
                ts: r.get(1)?,
                power_w: r.get(2)?,
                energy_kwh: r.get(3)?,
                leaf: leaf.try_into().unwrap_or([0; 32]),
            })
        })?
        .collect::<Result<_, _>>()?;
    let (first, last) = match (rows.first(), rows.last()) {
        (Some(f), Some(l)) if l.ts > f.ts => (f, l),
        _ => return Ok(()), // need at least two distinct timestamps
    };

    // Energy: trapezoidal integration of power over time (robust to the PZEM counter reset).
    let mut wh = 0.0;
    let mut counter_kwh = 0.0;
    for w in rows.windows(2) {
        let dt = ((w[1].ts - w[0].ts) as f64).min(MAX_GAP_S);
        wh += (w[0].power_w + w[1].power_w) / 2.0 * dt / 3600.0;
        let d = w[1].energy_kwh - w[0].energy_kwh;
        if d > 0.0 {
            counter_kwh += d; // negative = counter reset, skip
        }
    }
    let energy_mwh = (wh * 1000.0).round() as u64;
    let counter_mwh = (counter_kwh * 1e6).round() as i64;

    let leaves: Vec<[u8; 32]> = rows.iter().map(|r| r.leaf).collect();
    let root = MerkleTree::<Sha256>::from_leaves(&leaves).root().ok_or_else(|| anyhow::anyhow!("empty tree"))?;
    let index = dev.batch_count;
    let bpda = batch_pda(dpda, index);

    let sig = p
        .request()
        .accounts(accounts::AnchorBatch {
            registry: registry_pda(),
            device: *dpda,
            batch: bpda,
            attestor: p.payer(),
            system_program: system_program::ID,
        })
        .args(instruction::AnchorBatch {
            merkle_root: root,
            start_ts: first.ts,
            end_ts: last.ts,
            energy_mwh,
            reading_count: rows.len() as u32,
        })
        .send()?;

    let tx = db.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO batches (device_id, chain_index, start_ts, end_ts, energy_mwh, counter_mwh,
           reading_count, merkle_root, batch_pda, tx_sig, cluster, anchored_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            id,
            index as i64,
            first.ts,
            last.ts,
            energy_mwh as i64,
            counter_mwh,
            rows.len() as i64,
            root.to_vec(),
            bpda.to_string(),
            sig.to_string(),
            cfg.cluster,
            now_ms() / 1000,
        ],
    )?;
    let batch_id = tx.last_insert_rowid();
    let ef = crate::emission::pick(&crate::emission::load(&tx)?, first.ts);
    crate::emission::set_batch_factor(&tx, batch_id, ef.as_ref())?;
    {
        let mut upd = tx.prepare("UPDATE readings SET status = 'batched', batch_id = ?1, leaf_index = ?2 WHERE id = ?3")?;
        for (i, r) in rows.iter().enumerate() {
            upd.execute(params![batch_id, i as i64, r.id])?;
        }
    }
    tx.commit()?;
    let co2 = match &ef {
        Some(f) => format!(
            "{:.3} gCO2e (EF {:.4} {}{})",
            energy_mwh as f64 / 1e9 * f.ef_cm * 1e6,
            f.ef_cm,
            f.month,
            if f.provisional { " provisional" } else { "" }
        ),
        None => "no emission factor".into(),
    };
    println!(
        "[chain] {id} batch #{index}: {} readings, {energy_mwh} mWh (counter {counter_mwh} mWh), {co2}, root {}  tx {sig}",
        rows.len(),
        hex::encode(root)
    );
    Ok(())
}
