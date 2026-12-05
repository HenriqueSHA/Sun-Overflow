use std::time::{SystemTime, UNIX_EPOCH};

use anchor_client::{
    solana_sdk::{
        commitment_config::CommitmentConfig,
        hash::hash,
        native_token::LAMPORTS_PER_SOL,
        pubkey::Pubkey,
        signature::{read_keypair_file, Keypair, Signer},
    },
    Client, Cluster, Program,
};
use anchor_client::anchor_lang::system_program;
use energy_registry::{accounts, instruction, Batch, Device, Registry};

type Prog<'a> = Program<&'a Keypair>;

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64
}

fn registry_pda() -> Pubkey {
    Pubkey::find_program_address(&[b"registry"], &energy_registry::ID).0
}

fn device_pda(device_id: &str) -> Pubkey {
    Pubkey::find_program_address(&[b"device", device_id.as_bytes()], &energy_registry::ID).0
}

fn batch_pda(device: &Pubkey, index: u64) -> Pubkey {
    Pubkey::find_program_address(
        &[b"batch", device.as_ref(), &index.to_le_bytes()],
        &energy_registry::ID,
    )
    .0
}

fn anchor(
    program: &Prog,
    attestor: &Keypair,
    device: Pubkey,
    index: u64,
    root: [u8; 32],
    start_ts: i64,
    end_ts: i64,
    energy_mwh: u64,
    reading_count: u32,
) -> Result<String, anchor_client::ClientError> {
    program
        .request()
        .accounts(accounts::AnchorBatch {
            registry: registry_pda(),
            device,
            batch: batch_pda(&device, index),
            attestor: attestor.pubkey(),
            system_program: system_program::ID,
        })
        .args(instruction::AnchorBatch {
            merkle_root: root,
            start_ts,
            end_ts,
            energy_mwh,
            reading_count,
        })
        .signer(attestor)
        .send()
        .map(|s| s.to_string())
}

/// Full happy path plus the main rejections, in order, on one validator.
#[test]
fn registry_flow() {
    let wallet = std::env::var("ANCHOR_WALLET").expect("run with `anchor test`");
    let payer = read_keypair_file(&wallet).unwrap();
    let client = Client::new_with_options(Cluster::Localnet, &payer, CommitmentConfig::confirmed());
    let program = client.program(energy_registry::ID).unwrap();
    let rpc = program.rpc();

    // 1. initialize (idempotent, so the test can rerun on the same ledger)
    if rpc.get_account(&registry_pda()).is_err() {
        program
            .request()
            .accounts(accounts::Initialize {
                registry: registry_pda(),
                authority: payer.pubkey(),
                system_program: system_program::ID,
            })
            .args(instruction::Initialize {})
            .send()
            .expect("initialize");
    }
    let registry: Registry = program.account(registry_pda()).unwrap();
    assert_eq!(registry.authority, payer.pubkey());

    // 2. authorize a fresh backend keypair as attestor and fund it (it pays batch rent)
    let attestor = Keypair::new();
    let sig = rpc.request_airdrop(&attestor.pubkey(), LAMPORTS_PER_SOL).unwrap();
    while !rpc.confirm_transaction(&sig).unwrap() {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    program
        .request()
        .accounts(accounts::SetAttestor { registry: registry_pda(), authority: payer.pubkey() })
        .args(instruction::SetAttestor { attestor: attestor.pubkey(), allowed: true })
        .send()
        .expect("set_attestor");

    // 3. register a device (unique id per run)
    let device_id = format!("esp32-test-{}", now() % 1_000_000_000);
    let device = device_pda(&device_id);
    program
        .request()
        .accounts(accounts::RegisterDevice {
            registry: registry_pda(),
            device,
            authority: payer.pubkey(),
            system_program: system_program::ID,
        })
        .args(instruction::RegisterDevice { device_id: device_id.clone() })
        .send()
        .expect("register_device");

    // 4. anchor two consecutive batches
    let t0 = now() - 600;
    let root1 = hash(b"batch-1").to_bytes();
    let root2 = hash(b"batch-2").to_bytes();
    let tx = anchor(&program, &attestor, device, 0, root1, t0, t0 + 120, 1_023, 60).expect("batch 0");
    println!("batch 0 tx: {tx}");
    anchor(&program, &attestor, device, 1, root2, t0 + 120, t0 + 240, 977, 58).expect("batch 1");

    let b0: Batch = program.account(batch_pda(&device, 0)).unwrap();
    assert_eq!(b0.merkle_root, root1);
    assert_eq!((b0.start_ts, b0.end_ts, b0.energy_mwh, b0.reading_count), (t0, t0 + 120, 1_023, 60));
    assert_eq!(b0.attestor, attestor.pubkey());

    let d: Device = program.account(device).unwrap();
    assert_eq!(d.device_id, device_id);
    assert_eq!(d.batch_count, 2);
    assert_eq!(d.total_mwh, 2_000);
    assert_eq!(d.total_readings, 118);
    assert_eq!(d.last_end_ts, t0 + 240);

    // 5. rejections
    let root3 = hash(b"batch-3").to_bytes();
    assert!(
        anchor(&program, &attestor, device, 2, root3, t0 + 200, t0 + 300, 10, 5).is_err(),
        "overlapping period must be rejected"
    );
    assert!(
        anchor(&program, &attestor, device, 2, root3, t0 + 300, t0 + 300, 10, 5).is_err(),
        "empty period must be rejected"
    );
    assert!(
        anchor(&program, &attestor, device, 2, root3, t0 + 300, t0 + 360, 10, 0).is_err(),
        "batch without readings must be rejected"
    );
    assert!(
        anchor(&program, &attestor, device, 2, [0u8; 32], t0 + 300, t0 + 360, 10, 5).is_err(),
        "zero root must be rejected"
    );
    let intruder = Keypair::new();
    let sig = rpc.request_airdrop(&intruder.pubkey(), LAMPORTS_PER_SOL).unwrap();
    while !rpc.confirm_transaction(&sig).unwrap() {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    assert!(
        anchor(&program, &intruder, device, 2, root3, t0 + 300, t0 + 360, 10, 5).is_err(),
        "non-attestor must be rejected"
    );

    // 6. revoked attestor can no longer anchor
    program
        .request()
        .accounts(accounts::SetAttestor { registry: registry_pda(), authority: payer.pubkey() })
        .args(instruction::SetAttestor { attestor: attestor.pubkey(), allowed: false })
        .send()
        .expect("revoke");
    assert!(
        anchor(&program, &attestor, device, 2, root3, t0 + 300, t0 + 360, 10, 5).is_err(),
        "revoked attestor must be rejected"
    );

    // state unchanged by the rejected calls
    let d: Device = program.account(device).unwrap();
    assert_eq!(d.batch_count, 2);
}
