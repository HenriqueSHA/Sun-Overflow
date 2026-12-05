//! REST API for the dashboard. Polling-friendly (the meter publishes every ~2 s).
use std::sync::{mpsc::Sender, Arc, Mutex};

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use rs_merkle::{algorithms::Sha256, MerkleProof, MerkleTree};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::oneshot;

use crate::{chain::ChainReq, now_ms, Config};

/// A device counts as online if it published in the last N seconds.
const ONLINE_WINDOW_S: i64 = 15;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub chain: Arc<Mutex<Sender<ChainReq>>>,
    pub cfg: Config,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(|| async { Json(json!({"ok": true})) }))
        .route("/api/summary", get(summary))
        .route("/api/devices", get(devices))
        .route("/api/readings", get(readings))
        .route("/api/batches", get(batches))
        .route("/api/batches/{id}", get(batch))
        .route("/api/readings/{id}/proof", get(proof))
        .route("/api/readings/{id}/verify", get(verify))
        .with_state(state)
}

struct ApiError(StatusCode, String);
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error": self.1}))).into_response()
    }
}
impl<E: std::fmt::Display> From<E> for ApiError {
    fn from(e: E) -> Self {
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
    }
}
fn not_found(msg: &str) -> ApiError {
    ApiError(StatusCode::NOT_FOUND, msg.to_string())
}
type ApiResult = Result<Json<Value>, ApiError>;

fn explorer_tx(cluster: &str, sig: &str) -> String {
    match cluster {
        "devnet" | "d" => format!("https://explorer.solana.com/tx/{sig}?cluster=devnet"),
        _ => format!("https://explorer.solana.com/tx/{sig}?cluster=custom&customUrl=http%3A%2F%2Flocalhost%3A8899"),
    }
}

fn reading_json(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    let raw: Vec<u8> = r.get("raw")?;
    Ok(json!({
        "id": r.get::<_, i64>("id")?,
        "device_id": r.get::<_, String>("device_id")?,
        "event": r.get::<_, String>("event")?,
        "ts": r.get::<_, i64>("ts")?,
        "ts_source": r.get::<_, String>("ts_source")?,
        "voltage_v": r.get::<_, Option<f64>>("voltage_v")?,
        "current_a": r.get::<_, Option<f64>>("current_a")?,
        "power_w": r.get::<_, Option<f64>>("power_w")?,
        "energy_kwh": r.get::<_, Option<f64>>("energy_kwh")?,
        "frequency_hz": r.get::<_, Option<f64>>("frequency_hz")?,
        "pf": r.get::<_, Option<f64>>("pf")?,
        "status": r.get::<_, String>("status")?,
        "reject_reason": r.get::<_, Option<String>>("reject_reason")?,
        "batch_id": r.get::<_, Option<i64>>("batch_id")?,
        "leaf_hash": hex::encode(r.get::<_, Vec<u8>>("leaf_hash")?),
        "raw": String::from_utf8_lossy(&raw),
    }))
}

fn batch_json(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    let cluster: String = r.get("cluster")?;
    let sig: String = r.get("tx_sig")?;
    let mwh: i64 = r.get("energy_mwh")?;
    Ok(json!({
        "id": r.get::<_, i64>("id")?,
        "device_id": r.get::<_, String>("device_id")?,
        "chain_index": r.get::<_, i64>("chain_index")?,
        "start_ts": r.get::<_, i64>("start_ts")?,
        "end_ts": r.get::<_, i64>("end_ts")?,
        "energy_mwh": mwh,
        "energy_kwh": mwh as f64 / 1e6,
        "counter_mwh": r.get::<_, i64>("counter_mwh")?,
        "reading_count": r.get::<_, i64>("reading_count")?,
        "merkle_root": hex::encode(r.get::<_, Vec<u8>>("merkle_root")?),
        "batch_pda": r.get::<_, String>("batch_pda")?,
        "tx_sig": sig,
        "explorer_url": explorer_tx(&cluster, &sig),
        "cluster": cluster,
        "anchored_at": r.get::<_, i64>("anchored_at")?,
        "emission_factor": r.get::<_, Option<f64>>("ef_cm")?.map(|cm| json!({
            "method": "combined_margin",
            "tco2_per_mwh": cm,
            "month": r.get::<_, Option<String>>("ef_month").ok().flatten(),
            "provisional": r.get::<_, Option<bool>>("ef_provisional").ok().flatten().unwrap_or(true),
            "source": r.get::<_, Option<String>>("ef_source").ok().flatten(),
        })),
        "avoided_kgco2e": r.get::<_, Option<f64>>("ef_cm")?.map(|cm| mwh as f64 / 1e9 * cm * 1000.0),
    }))
}

#[derive(Deserialize)]
struct ListQ {
    device: Option<String>,
    limit: Option<u32>,
}

async fn summary(State(s): State<AppState>) -> ApiResult {
    let db = s.db.lock().unwrap();
    // Avoided CO2 is summed batch by batch, each with the factor of its own month.
    let (batches, readings, mwh, tco2e, provisional, no_factor): (i64, i64, i64, f64, i64, i64) = db.query_row(
        "SELECT COUNT(*), COALESCE(SUM(reading_count),0), COALESCE(SUM(energy_mwh),0),
                COALESCE(SUM(energy_mwh / 1e9 * ef_cm),0),
                COALESCE(SUM(ef_provisional = 1),0), COALESCE(SUM(ef_cm IS NULL),0)
         FROM batches",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
    )?;
    let latest = crate::emission::load(&db)?.pop().map(|f| {
        json!({"month": f.month, "om": f.om, "bm": f.bm, "combined": f.combined(), "status": f.status, "source": f.source})
    });
    let pending: i64 = db.query_row("SELECT COUNT(*) FROM readings WHERE status = 'pending'", [], |r| r.get(0))?;
    Ok(Json(json!({
        "anchored_batches": batches,
        "anchored_readings": readings,
        "pending_readings": pending,
        "energy_mwh": mwh,
        "energy_kwh": mwh as f64 / 1e6,
        "emission_factor_method": "combined_margin (0.75 operating + 0.25 build, MCTI)",
        "latest_emission_factor": latest,
        "provisional_factor_batches": provisional,
        "batches_without_factor": no_factor,
        "avoided_tco2e": tco2e,
        "avoided_kgco2e": tco2e * 1000.0,
        "cluster": s.cfg.cluster,
        "program_id": energy_registry::ID.to_string(),
        "batch_secs": s.cfg.batch_secs,
    })))
}

async fn devices(State(s): State<AppState>) -> ApiResult {
    let db = s.db.lock().unwrap();
    let now = now_ms();
    let mut st = db.prepare(
        "SELECT r.*, (SELECT COUNT(*) FROM batches b WHERE b.device_id = r.device_id) AS batches,
                (SELECT COALESCE(SUM(energy_mwh),0) FROM batches b WHERE b.device_id = r.device_id) AS mwh
         FROM readings r
         WHERE r.id IN (SELECT MAX(id) FROM readings GROUP BY device_id)
         ORDER BY r.device_id",
    )?;
    let list: Vec<Value> = st
        .query_map([], |r| {
            let received: i64 = r.get("received_at")?;
            Ok(json!({
                "device_id": r.get::<_, String>("device_id")?,
                "online": (now - received) / 1000 <= ONLINE_WINDOW_S,
                "last_seen_ms": received,
                "anchored_batches": r.get::<_, i64>("batches")?,
                "anchored_mwh": r.get::<_, i64>("mwh")?,
                "last": reading_json(r)?,
            }))
        })?
        .collect::<Result<_, _>>()?;
    Ok(Json(json!(list)))
}

async fn readings(State(s): State<AppState>, Query(q): Query<ListQ>) -> ApiResult {
    let db = s.db.lock().unwrap();
    let limit = q.limit.unwrap_or(60).min(1000);
    let mut st = db.prepare(
        "SELECT * FROM readings WHERE (?1 IS NULL OR device_id = ?1) ORDER BY id DESC LIMIT ?2",
    )?;
    let list: Vec<Value> = st.query_map(params![q.device, limit], reading_json)?.collect::<Result<_, _>>()?;
    Ok(Json(json!(list)))
}

async fn batches(State(s): State<AppState>, Query(q): Query<ListQ>) -> ApiResult {
    let db = s.db.lock().unwrap();
    let limit = q.limit.unwrap_or(20).min(500);
    let mut st =
        db.prepare("SELECT * FROM batches WHERE (?1 IS NULL OR device_id = ?1) ORDER BY id DESC LIMIT ?2")?;
    let list: Vec<Value> = st.query_map(params![q.device, limit], batch_json)?.collect::<Result<_, _>>()?;
    Ok(Json(json!(list)))
}

async fn batch(State(s): State<AppState>, Path(id): Path<i64>) -> ApiResult {
    let db = s.db.lock().unwrap();
    let b = db
        .query_row("SELECT * FROM batches WHERE id = ?1", [id], batch_json)
        .optional()?
        .ok_or_else(|| not_found("batch not found"))?;
    let mut st = db.prepare("SELECT * FROM readings WHERE batch_id = ?1 ORDER BY leaf_index")?;
    let rs: Vec<Value> = st.query_map([id], reading_json)?.collect::<Result<_, _>>()?;
    Ok(Json(json!({"batch": b, "readings": rs})))
}

/// Builds the Merkle proof of a reading from the DB. Returns (json, batch device, chain index, root, ok).
fn build_proof(db: &Connection, id: i64) -> Result<(Value, String, u64, [u8; 32]), ApiError> {
    let (batch_id, leaf_index): (Option<i64>, Option<i64>) = db
        .query_row("SELECT batch_id, leaf_index FROM readings WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(|| not_found("reading not found"))?;
    let (Some(batch_id), Some(leaf_index)) = (batch_id, leaf_index) else {
        return Err(ApiError(StatusCode::CONFLICT, "reading is not in an anchored batch yet".into()));
    };
    let reading = db.query_row("SELECT * FROM readings WHERE id = ?1", [id], reading_json)?;
    let b = db.query_row("SELECT * FROM batches WHERE id = ?1", [batch_id], batch_json)?;
    let (device_id, chain_index, root): (String, i64, Vec<u8>) = db.query_row(
        "SELECT device_id, chain_index, merkle_root FROM batches WHERE id = ?1",
        [batch_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let leaves: Vec<[u8; 32]> = db
        .prepare("SELECT leaf_hash FROM readings WHERE batch_id = ?1 ORDER BY leaf_index")?
        .query_map([batch_id], |r| r.get::<_, Vec<u8>>(0))?
        .map(|v| v.map(|h| h.try_into().unwrap_or([0u8; 32])))
        .collect::<Result<_, _>>()?;
    let root: [u8; 32] = root.try_into().map_err(|_| ApiError::from("bad root in db"))?;
    let idx = leaf_index as usize;
    let tree = MerkleTree::<Sha256>::from_leaves(&leaves);
    let proof = tree.proof(&[idx]);
    let valid = proof.verify(root, &[idx], &[leaves[idx]], leaves.len());
    let hashes: Vec<String> = proof.proof_hashes().iter().map(hex::encode).collect();
    let body = json!({
        "reading": reading,
        "batch": b,
        "leaf_index": idx,
        "total_leaves": leaves.len(),
        "leaf_hash": hex::encode(leaves[idx]),
        "proof_hashes": hashes,
        "proof_bytes": hex::encode(proof.to_bytes()),
        "merkle_root": hex::encode(root),
        "proof_valid_against_db_root": valid,
        "hash": "sha256(raw payload bytes); tree = rs_merkle Sha256 (odd node promoted)",
    });
    Ok((body, device_id, chain_index as u64, root))
}

async fn proof(State(s): State<AppState>, Path(id): Path<i64>) -> ApiResult {
    let db = s.db.lock().unwrap();
    Ok(Json(build_proof(&db, id)?.0))
}

/// Full audit: proof from the DB checked against the root read from the Solana account.
async fn verify(State(s): State<AppState>, Path(id): Path<i64>) -> ApiResult {
    let (mut body, device_id, index, db_root) = {
        let db = s.db.lock().unwrap();
        build_proof(&db, id)?
    };
    let (tx, rx) = oneshot::channel();
    s.chain
        .lock()
        .unwrap()
        .send(ChainReq::BatchRoot { device_id, index, reply: tx })
        .map_err(|_| ApiError::from("chain worker stopped"))?;
    let onchain = rx.await.map_err(|_| ApiError::from("chain worker dropped the request"))?;
    let leaf: [u8; 32] = hex::decode(body["leaf_hash"].as_str().unwrap_or_default())?
        .try_into()
        .map_err(|_| ApiError::from("bad leaf"))?;
    let proof = MerkleProof::<Sha256>::from_bytes(&hex::decode(body["proof_bytes"].as_str().unwrap_or_default())?)?;
    let idx = body["leaf_index"].as_u64().unwrap_or(0) as usize;
    let total = body["total_leaves"].as_u64().unwrap_or(0) as usize;
    match onchain {
        Ok(root) => {
            body["onchain_root"] = json!(hex::encode(root));
            body["onchain_matches_db"] = json!(root == db_root);
            body["verified"] = json!(proof.verify(root, &[idx], &[leaf], total));
        }
        Err(e) => {
            body["onchain_error"] = json!(e);
            body["verified"] = json!(false);
        }
    }
    Ok(Json(body))
}
