//! registry-admin: sets up and inspects the energy_registry program.
//!
//! Typical local flow:
//!   solana-test-validator -r            (separate terminal)
//!   anchor deploy
//!   cargo run -p registry-admin -- setup
//!   cargo run -p registry-admin -- status
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anchor_client::{
    anchor_lang::system_program,
    solana_sdk::{
        commitment_config::CommitmentConfig,
        hash::hash,
        native_token::LAMPORTS_PER_SOL,
        pubkey::Pubkey,
        signature::{read_keypair_file, write_keypair_file, Keypair, Signer},
    },
    Client, Cluster, Program,
};
use clap::{Parser, Subcommand};
use energy_registry::{accounts, instruction, Batch, Device, Registry};

type Res<T> = Result<T, Box<dyn std::error::Error>>;
type Prog = Program<std::rc::Rc<Keypair>>;

#[derive(Parser)]
#[command(name = "registry-admin", about = "Admin CLI for the energy_registry Solana program")]
struct Cli {
    /// Cluster: localnet, devnet or an RPC URL
    #[arg(long, short = 'u', default_value = "localnet", global = true)]
    cluster: String,
    /// Authority wallet (pays fees and owns the registry)
    #[arg(long, env = "ANCHOR_WALLET", default_value = "~/.config/solana/id.json", global = true)]
    wallet: String,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// One-shot setup: initialize, create + fund + authorize the backend key, register the device
    Setup {
        #[arg(long, default_value = "esp32-pzem004t-01")]
        device: String,
        /// Backend (attestor) keypair; created if missing. Keep it out of Git.
        #[arg(long, default_value = "~/.config/sun-overflow/backend.json")]
        backend_key: String,
        /// SOL sent to the backend key (it pays the rent of each batch account)
        #[arg(long, default_value_t = 1.0)]
        fund_sol: f64,
    },
    /// Create the registry (idempotent)
    Init,
    /// Authorize (or revoke with --revoke) an attestor key
    SetAttestor {
        pubkey: Pubkey,
        #[arg(long)]
        revoke: bool,
    },
    /// Register a meter by id (1 to 32 bytes)
    RegisterDevice { device_id: String },
    /// Show registry, device totals and the latest batches
    Status {
        #[arg(long, default_value = "esp32-pzem004t-01")]
        device: String,
        /// How many of the latest batches to list
        #[arg(long, default_value_t = 5)]
        last: u64,
    },
    /// Anchor a fake batch signed by the backend key (to test the dashboard without the meter)
    DemoBatch {
        #[arg(long, default_value = "esp32-pzem004t-01")]
        device: String,
        #[arg(long, default_value = "~/.config/sun-overflow/backend.json")]
        backend_key: String,
        /// Energy in the batch, in mWh
        #[arg(long, default_value_t = 1_000)]
        energy_mwh: u64,
        /// Batch length in seconds, ending now
        #[arg(long, default_value_t = 60)]
        seconds: i64,
    },
}

fn expand(p: &str) -> PathBuf {
    match p.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(rest),
        None => PathBuf::from(p),
    }
}

fn cluster(s: &str) -> Res<Cluster> {
    Ok(match s {
        "localnet" | "l" => Cluster::Localnet,
        "devnet" | "d" => Cluster::Devnet,
        url => Cluster::Custom(url.to_string(), url.replace("http", "ws").replace(":8899", ":8900")),
    })
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64
}

fn registry_pda() -> Pubkey {
    Pubkey::find_program_address(&[b"registry"], &energy_registry::ID).0
}
fn device_pda(id: &str) -> Pubkey {
    Pubkey::find_program_address(&[b"device", id.as_bytes()], &energy_registry::ID).0
}
fn batch_pda(device: &Pubkey, i: u64) -> Pubkey {
    Pubkey::find_program_address(&[b"batch", device.as_ref(), &i.to_le_bytes()], &energy_registry::ID).0
}

fn exists(p: &Prog, key: &Pubkey) -> bool {
    p.rpc().get_account(key).is_ok()
}

fn load_or_create(path: &Path) -> Res<Keypair> {
    if path.exists() {
        return read_keypair_file(path).map_err(|e| format!("read {}: {e}", path.display()).into());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let kp = Keypair::new();
    write_keypair_file(&kp, path).map_err(|e| format!("write {}: {e}", path.display()))?;
    println!("created backend key {} at {}", kp.pubkey(), path.display());
    Ok(kp)
}

fn init(p: &Prog, authority: &Pubkey) -> Res<()> {
    if exists(p, &registry_pda()) {
        println!("registry already exists: {}", registry_pda());
        return Ok(());
    }
    let sig = p
        .request()
        .accounts(accounts::Initialize {
            registry: registry_pda(),
            authority: *authority,
            system_program: system_program::ID,
        })
        .args(instruction::Initialize {})
        .send()?;
    println!("registry created: {}  tx {sig}", registry_pda());
    Ok(())
}

fn set_attestor(p: &Prog, authority: &Pubkey, key: Pubkey, allowed: bool) -> Res<()> {
    let reg: Registry = p.account(registry_pda())?;
    if reg.attestors.contains(&key) == allowed {
        println!("attestor {key} already {}", if allowed { "authorized" } else { "revoked" });
        return Ok(());
    }
    let sig = p
        .request()
        .accounts(accounts::SetAttestor { registry: registry_pda(), authority: *authority })
        .args(instruction::SetAttestor { attestor: key, allowed })
        .send()?;
    println!("attestor {key} {}  tx {sig}", if allowed { "authorized" } else { "revoked" });
    Ok(())
}

fn register_device(p: &Prog, authority: &Pubkey, id: &str) -> Res<()> {
    let pda = device_pda(id);
    if exists(p, &pda) {
        println!("device {id} already registered: {pda}");
        return Ok(());
    }
    let sig = p
        .request()
        .accounts(accounts::RegisterDevice {
            registry: registry_pda(),
            device: pda,
            authority: *authority,
            system_program: system_program::ID,
        })
        .args(instruction::RegisterDevice { device_id: id.to_string() })
        .send()?;
    println!("device {id} registered: {pda}  tx {sig}");
    Ok(())
}

fn fund(p: &Prog, from: &Pubkey, to: &Pubkey, sol: f64) -> Res<()> {
    let target = (sol * LAMPORTS_PER_SOL as f64) as u64;
    let balance = p.rpc().get_balance(to)?;
    if balance >= target {
        println!("backend key already has {:.3} SOL", balance as f64 / LAMPORTS_PER_SOL as f64);
        return Ok(());
    }
    #[allow(deprecated)]
    let ix = anchor_client::solana_sdk::system_instruction::transfer(from, to, target - balance);
    let sig = p.request().instruction(ix).send()?;
    println!("funded backend key with {:.3} SOL  tx {sig}", (target - balance) as f64 / LAMPORTS_PER_SOL as f64);
    Ok(())
}

fn status(p: &Prog, id: &str, last: u64) -> Res<()> {
    println!("program  {}", energy_registry::ID);
    if !exists(p, &registry_pda()) {
        println!("registry not initialized (run `setup`)");
        return Ok(());
    }
    let reg: Registry = p.account(registry_pda())?;
    println!("registry {}  authority {}", registry_pda(), reg.authority);
    for a in &reg.attestors {
        println!("  attestor {a}");
    }
    let dpda = device_pda(id);
    if !exists(p, &dpda) {
        println!("device {id}: not registered");
        return Ok(());
    }
    let d: Device = p.account(dpda)?;
    println!(
        "device {} ({dpda})\n  batches {}  readings {}  energy {} mWh ({:.6} kWh)  last_end_ts {}",
        d.device_id,
        d.batch_count,
        d.total_readings,
        d.total_mwh,
        d.total_mwh as f64 / 1e6,
        d.last_end_ts
    );
    for i in d.batch_count.saturating_sub(last)..d.batch_count {
        let b: Batch = p.account(batch_pda(&dpda, i))?;
        let root: String = b.merkle_root.iter().map(|x| format!("{x:02x}")).collect();
        println!(
            "  #{i} {}..{} ({}s)  {} mWh  {} readings  root {}",
            b.start_ts,
            b.end_ts,
            b.end_ts - b.start_ts,
            b.energy_mwh,
            b.reading_count,
            root
        );
    }
    Ok(())
}

fn demo_batch(p: &Prog, backend: &Keypair, id: &str, energy_mwh: u64, seconds: i64) -> Res<()> {
    let dpda = device_pda(id);
    let d: Device = p.account(dpda)?;
    let end = now();
    let start = (end - seconds).max(d.last_end_ts);
    if start >= end {
        return Err("previous batch ends in the future; wait or use a shorter --seconds".into());
    }
    let readings = ((end - start) / 2).max(1) as u32; // the meter publishes every ~2 s
    let root = hash(format!("demo-{id}-{start}-{end}").as_bytes()).to_bytes();
    let sig = p
        .request()
        .accounts(accounts::AnchorBatch {
            registry: registry_pda(),
            device: dpda,
            batch: batch_pda(&dpda, d.batch_count),
            attestor: backend.pubkey(),
            system_program: system_program::ID,
        })
        .args(instruction::AnchorBatch {
            merkle_root: root,
            start_ts: start,
            end_ts: end,
            energy_mwh,
            reading_count: readings,
        })
        .signer(backend)
        .send()?;
    println!("batch #{} anchored ({energy_mwh} mWh, {readings} readings)  tx {sig}", d.batch_count);
    Ok(())
}

fn main() -> Res<()> {
    let cli = Cli::parse();
    let wallet_path = expand(&cli.wallet);
    let payer = std::rc::Rc::new(
        read_keypair_file(&wallet_path).map_err(|e| format!("wallet {}: {e}", wallet_path.display()))?,
    );
    let authority = payer.pubkey();
    let client = Client::new_with_options(cluster(&cli.cluster)?, payer, CommitmentConfig::confirmed());
    let p = client.program(energy_registry::ID)?;
    if !exists(&p, &energy_registry::ID) {
        return Err(format!("program {} is not deployed on {} (run `anchor deploy`)", energy_registry::ID, cli.cluster).into());
    }

    match cli.cmd {
        Cmd::Setup { device, backend_key, fund_sol } => {
            init(&p, &authority)?;
            let backend = load_or_create(&expand(&backend_key))?;
            fund(&p, &authority, &backend.pubkey(), fund_sol)?;
            set_attestor(&p, &authority, backend.pubkey(), true)?;
            register_device(&p, &authority, &device)?;
            println!("\nready. backend attestor: {}", backend.pubkey());
        }
        Cmd::Init => init(&p, &authority)?,
        Cmd::SetAttestor { pubkey, revoke } => set_attestor(&p, &authority, pubkey, !revoke)?,
        Cmd::RegisterDevice { device_id } => register_device(&p, &authority, &device_id)?,
        Cmd::Status { device, last } => status(&p, &device, last)?,
        Cmd::DemoBatch { device, backend_key, energy_mwh, seconds } => {
            let backend = read_keypair_file(expand(&backend_key)).map_err(|e| format!("backend key: {e}"))?;
            demo_batch(&p, &backend, &device, energy_mwh, seconds)?;
        }
    }
    Ok(())
}
