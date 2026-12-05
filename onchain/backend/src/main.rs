//! sun-backend: MQTT (pzem/dados) -> SQLite -> Merkle batches -> energy_registry on Solana -> REST API.
//!
//! Local flow (from onchain/):
//!   solana-test-validator -r                      (separate terminal)
//!   anchor deploy && cargo run -p registry-admin -- setup
//!   cargo run -p sun-backend
//!   cargo run -p sun-backend --bin simulator      (optional, fake meter)
mod api;
mod chain;
mod db;
mod emission;
mod ingest;

use std::{
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use clap::Parser;
use tower_http::{cors::CorsLayer, services::ServeDir};

#[derive(Parser, Clone)]
#[command(name = "sun-backend", about = "Sun Overflow backend: MQTT ingest, Merkle batching, Solana anchoring, API")]
pub struct Config {
    #[arg(long, env = "MQTT_HOST", default_value = "172.20.10.3")]
    pub mqtt_host: String,
    #[arg(long, env = "MQTT_PORT", default_value_t = 1883)]
    pub mqtt_port: u16,
    #[arg(long, env = "MQTT_TOPIC", default_value = "pzem/dados")]
    pub mqtt_topic: String,
    /// SQLite file
    #[arg(long, env = "DB_PATH", default_value = "data/sun.db")]
    pub db: PathBuf,
    /// localnet, devnet or an RPC URL
    #[arg(long, short = 'u', env = "CLUSTER", default_value = "localnet")]
    pub cluster: String,
    /// Attestor keypair created by `registry-admin setup`
    #[arg(long, env = "BACKEND_KEY", default_value = "~/.config/sun-overflow/backend.json", value_parser = expand)]
    pub backend_key: PathBuf,
    /// Seconds between batches
    #[arg(long, env = "BATCH_SECS", default_value_t = 60)]
    pub batch_secs: u64,
    /// CSV with the MCTI combined-margin factors per month (operating + build margin)
    #[arg(long, env = "EMISSION_FACTORS_CSV", default_value = "backend/emission_factors.csv")]
    pub emission_factors: PathBuf,
    #[arg(long, env = "API_ADDR", default_value = "0.0.0.0:8787")]
    pub api_addr: String,
    /// Static dashboard folder served at /
    #[arg(long, env = "STATIC_DIR", default_value = "backend/static")]
    pub static_dir: PathBuf,
}

fn expand(p: &str) -> Result<PathBuf, String> {
    Ok(match p.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(rest),
        None => PathBuf::from(p),
    })
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cfg = Config::parse();
    let mut api_db = db::open(&cfg.db)?; // creates the schema before the workers start
    emission::sync(&mut api_db, &cfg.emission_factors)?;

    let c = cfg.clone();
    thread::Builder::new().name("ingest".into()).spawn(move || {
        if let Err(e) = ingest::run(c) {
            eprintln!("[ingest] stopped: {e}");
        }
    })?;

    let (chain_tx, chain_rx) = mpsc::channel();
    let c = cfg.clone();
    thread::Builder::new().name("chain".into()).spawn(move || {
        if let Err(e) = chain::run(c, chain_rx) {
            eprintln!("[chain] stopped: {e}");
        }
    })?;

    let state = api::AppState { db: Arc::new(Mutex::new(api_db)), chain: Arc::new(Mutex::new(chain_tx)), cfg: cfg.clone() };
    let app = api::router(state)
        .fallback_service(ServeDir::new(&cfg.static_dir))
        .layer(CorsLayer::permissive());
    let listener = tokio::net::TcpListener::bind(&cfg.api_addr).await?;
    println!("[api] http://{}  (program {})", cfg.api_addr, energy_registry::ID);
    axum::serve(listener, app).await?;
    Ok(())
}
